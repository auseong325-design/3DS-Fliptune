// SPDX-License-Identifier: MIT
//! A paper bus line. Only a change of song turns the page. The landscape
//! follows the playback clock. The dots at the bottom follow the duration.
use crate::{
    art::{self, book::*},
    build::even,
    kit::{self, ease},
    model::{Cover, Playing},
    scene::{Moment, Scene},
    words::{length, time, Words},
};
use alloc::string::String;
use core::f32::consts::{FRAC_PI_2, PI};
use ft_draw::{Align, Blend, Font, List, Rect, Rgba, Sprite, Tex, Type};
use ft_text::turn;

pub const INK: Rgba = Rgba::hex(0x46302C);
pub const NOTE: Rgba = Rgba::hex(0xAA5C48);
pub const FAINT: Rgba = Rgba::hex(0x967660);
/// Cream paper is packed as light and dark alone: this is its colour
pub const CREAM: Rgba = Rgba::hex(0xFFFAED);
/// Shadows on paper
pub const SHADE: Rgba = Rgba::hex(0x3E2628);
const STRING: Rgba = Rgba::hex(0xCDBBA2);

/// Seconds for turning a page
const TURN: f32 = 0.5;
/// The sheets reach this far past both sides of the screen; the fold in the middle of the book
const BEYOND: f32 = 8.0;
const SPINE: f32 = 200.0;
/// Where the page behind ends and the one in front begins
const HINGE: f32 = 176.0;

/// What stands on the hills
#[derive(Clone, Copy)]
enum Is {
    Church,
    Hut,
    Cottage,
    Shop,
    Pine,
    Fir,
    Leafy,
}
use Is::*;
const CASTS: [&Sprite; 7] = [
    &CHURCH_DAY_CAST,
    &HUT_DAY_CAST,
    &COTTAGE_DAY_CAST,
    &SHOP_DAY_CAST,
    &PINE_DAY_CAST,
    &FIR_DAY_CAST,
    &LEAFY_DAY_CAST,
];

/// Something on a thread from above: picture, its shadow, left top corner, place of the thread, depth
struct Hung(&'static Sprite, &'static Sprite, f32, f32, f32, f32);
struct Print {
    sky: &'static Sprite,
    hills: [&'static Sprite; 3],
    road: &'static Sprite,
    grass: &'static Sprite,
    /// In the order of `Is`
    things: [&'static Sprite; 7],
    hung: &'static [Hung],
    tint: Rgba,
}
// The order of `PRINTS`; the second is the evening
const DAY: usize = 0;
const RAIN: usize = 2;
const SNOW: usize = 3;
static PRINTS: [Print; 8] = [
    Print {
        sky: &SKY_DAY,
        hills: [&FAR_DAY, &MID_DAY, &NEAR_DAY],
        road: &ROAD_DAY,
        grass: &GRASS_DAY,
        things: [&CHURCH_DAY, &HUT_DAY, &COTTAGE_DAY, &SHOP_DAY, &PINE_DAY, &FIR_DAY, &LEAFY_DAY],
        hung: &[
            Hung(&SUN, &SUN_CAST, 292.0, 11.0, 34.0, 11.0),
            Hung(&CLOUD, &CLOUD_CAST, 226.0, 20.0, 21.0, 9.0),
            Hung(&CLOUD, &CLOUD_CAST, 340.0, 90.0, 21.0, 8.0),
        ],
        tint: Rgba::WHITE,
    },
    Print {
        sky: &SKY_EVENING,
        hills: [&FAR_EVENING, &MID_EVENING, &NEAR_EVENING],
        road: &ROAD_EVENING,
        grass: &GRASS_EVENING,
        things: [
            &CHURCH_EVENING,
            &HUT_EVENING,
            &COTTAGE_EVENING,
            &SHOP_EVENING,
            &PINE_EVENING,
            &FIR_EVENING,
            &LEAFY_EVENING,
        ],
        hung: &[
            Hung(&STAR, &STAR_CAST, 228.0, 38.0, 8.0, 11.0),
            Hung(&STAR_SMALL, &STAR_SMALL_CAST, 262.0, 22.0, 7.0, 11.0),
            Hung(&STAR, &STAR_CAST, 290.0, 48.0, 8.0, 10.0),
            Hung(&STAR_SMALL, &STAR_SMALL_CAST, 380.0, 40.0, 7.0, 11.0),
            Hung(&STAR_SMALL, &STAR_SMALL_CAST, 14.0, 102.0, 7.0, 11.0),
            Hung(&MOON, &MOON_CAST, 322.0, 24.0, 17.0, 10.0),
            Hung(&CLOUD_PINK, &CLOUD_PINK_CAST, 352.0, 84.0, 18.0, 8.0),
        ],
        tint: Rgba::WHITE,
    },
    Print {
        sky: &SKY_RAIN,
        hills: [&FAR_DAY, &MID_DAY, &NEAR_DAY],
        road: &ROAD_DAY,
        grass: &GRASS_DAY,
        things: [&CHURCH_RAIN, &HUT_RAIN, &COTTAGE_RAIN, &SHOP_RAIN, &PINE_DAY, &FIR_DAY, &LEAFY_DAY],
        hung: &[
            Hung(&DROP, &DROP_CAST, 18.0, 102.0, 4.0, 10.0),
            Hung(&DROP, &DROP_CAST, 60.0, 92.0, 4.0, 11.0),
            Hung(&DROP, &DROP_CAST, 128.0, 98.0, 4.0, 10.0),
            Hung(&DROP, &DROP_CAST, 176.0, 90.0, 4.0, 11.0),
            Hung(&DROP, &DROP_CAST, 228.0, 72.0, 4.0, 10.0),
            Hung(&DROP, &DROP_CAST, 292.0, 58.0, 4.0, 11.0),
            Hung(&DROP, &DROP_CAST, 326.0, 100.0, 4.0, 9.0),
            Hung(&DROP, &DROP_CAST, 340.0, 78.0, 4.0, 11.0),
            Hung(&DROP, &DROP_CAST, 362.0, 96.0, 4.0, 9.0),
            Hung(&DROP, &DROP_CAST, 386.0, 84.0, 4.0, 10.0),
            Hung(&CLOUD_DARK, &CLOUD_DARK_CAST, 222.0, 26.0, 29.0, 9.0),
            Hung(&CLOUD_GREY, &CLOUD_GREY_CAST, 302.0, 18.0, 39.0, 8.0),
        ],
        tint: Rgba::hex(0xC6CDD6),
    },
    Print {
        sky: &SKY_SNOW,
        hills: [&FAR_SNOW, &MID_SNOW, &NEAR_SNOW],
        road: &ROAD_SNOW,
        grass: &GRASS_SNOW,
        things: [&CHURCH_SNOW, &HUT_SNOW, &COTTAGE_SNOW, &SHOP_SNOW, &PINE_SNOW, &FIR_SNOW, &LEAFY_SNOW],
        hung: &[
            Hung(&FLAKE, &FLAKE_CAST, 226.0, 34.0, 11.0, 10.0),
            Hung(&FLAKE_SMALL, &FLAKE_SMALL_CAST, 262.0, 52.0, 8.0, 11.0),
            Hung(&FLAKE_SMALL, &FLAKE_SMALL_CAST, 286.0, 24.0, 8.0, 11.0),
            Hung(&FLAKE, &FLAKE_CAST, 316.0, 54.0, 11.0, 9.0),
            Hung(&FLAKE_SMALL, &FLAKE_SMALL_CAST, 344.0, 32.0, 8.0, 11.0),
            Hung(&FLAKE, &FLAKE_CAST, 370.0, 66.0, 11.0, 10.0),
            Hung(&FLAKE_SMALL, &FLAKE_SMALL_CAST, 14.0, 104.0, 8.0, 10.0),
            Hung(&FLAKE_SMALL, &FLAKE_SMALL_CAST, 140.0, 98.0, 8.0, 11.0),
            Hung(&CLOUD, &CLOUD_CAST, 334.0, 88.0, 21.0, 8.0),
        ],
        tint: Rgba::WHITE,
    },
    Print {
        sky: &SKY_SPRING,
        hills: [&FAR_DAY, &MID_DAY, &NEAR_DAY],
        road: &ROAD_DAY,
        grass: &GRASS_DAY,
        things: [&CHURCH_DAY, &HUT_DAY, &COTTAGE_DAY, &SHOP_DAY, &PINE_DAY, &FIR_DAY, &LEAFY_SPRING],
        hung: &[
            Hung(&CLOUD_PINK, &CLOUD_PINK_CAST, 295.0, 18.0, 20.0, 9.0),
            Hung(&BLOSSOM, &BLOSSOM_CAST, 230.0, 35.0, 11.0, 11.0),
            Hung(&BLOSSOM, &BLOSSOM_CAST, 265.0, 12.0, 11.0, 10.0),
            Hung(&BLOSSOM, &BLOSSOM_CAST, 355.0, 47.0, 11.0, 9.0),
            Hung(&BLOSSOM, &BLOSSOM_CAST, 62.0, 96.0, 11.0, 11.0),
        ],
        tint: Rgba::hex(0xfff4ef),
    },
    Print {
        sky: &SKY_BREEZE,
        hills: [&FAR_DAY, &MID_DAY, &NEAR_DAY],
        road: &ROAD_DAY,
        grass: &GRASS_DAY,
        things: [&CHURCH_DAY, &HUT_DAY, &COTTAGE_DAY, &SHOP_DAY, &PINE_DAY, &FIR_DAY, &LEAFY_DAY],
        hung: &[
            Hung(&CLOUD, &CLOUD_CAST, 231.0, 37.0, 22.0, 9.0),
            Hung(&CLOUD, &CLOUD_CAST, 339.0, 62.0, 21.0, 9.0),
            Hung(&KITE, &KITE_CAST, 288.0, 9.0, 30.0, 10.0),
        ],
        tint: Rgba::hex(0xd6faff),
    },
    Print {
        sky: &SKY_HARVEST,
        hills: [&FAR_DAY, &MID_DAY, &NEAR_DAY],
        road: &ROAD_DAY,
        grass: &GRASS_DAY,
        things: [&CHURCH_EVENING, &HUT_EVENING, &COTTAGE_DAY, &SHOP_DAY, &PINE_DAY, &FIR_DAY, &LEAFY_HARVEST],
        hung: &[
            Hung(&CLOUD_PINK, &CLOUD_PINK_CAST, 229.0, 36.0, 20.0, 9.0),
            Hung(&MAPLE, &MAPLE_CAST, 281.0, 17.0, 13.0, 10.0),
            Hung(&MAPLE, &MAPLE_CAST, 325.0, 36.0, 13.0, 9.0),
            Hung(&MAPLE, &MAPLE_CAST, 359.0, 14.0, 13.0, 11.0),
            Hung(&MAPLE, &MAPLE_CAST, 115.0, 93.0, 13.0, 9.0),
        ],
        tint: Rgba::hex(0xffbc80),
    },
    Print {
        sky: &SKY_ORBIT,
        hills: [&FAR_EVENING, &MID_EVENING, &NEAR_EVENING],
        road: &ROAD_EVENING,
        grass: &GRASS_EVENING,
        things: [
            &CHURCH_EVENING,
            &HUT_EVENING,
            &COTTAGE_EVENING,
            &SHOP_EVENING,
            &PINE_EVENING,
            &FIR_EVENING,
            &LEAFY_EVENING,
        ],
        hung: &[
            Hung(&STAR, &STAR_CAST, 240.0, 42.0, 8.0, 10.0),
            Hung(&STAR_SMALL, &STAR_SMALL_CAST, 272.0, 14.0, 7.0, 11.0),
            Hung(&SATURN, &SATURN_CAST, 299.0, 19.0, 25.0, 10.0),
            Hung(&STAR_SMALL, &STAR_SMALL_CAST, 361.0, 51.0, 7.0, 10.0),
            Hung(&STAR, &STAR_CAST, 26.0, 96.0, 8.0, 11.0),
            Hung(&STAR_SMALL, &STAR_SMALL_CAST, 158.0, 102.0, 7.0, 10.0),
        ],
        tint: Rgba::hex(0xabc5ff),
    },
];

/// How a page is set up: left top corners of what stands behind the hill in the middle and on it, and the board
struct Plan {
    behind: &'static [(Is, f32, f32)],
    front: &'static [(Is, f32, f32)],
    board: f32,
    snowman: (f32, f32),
}
static PLANS: [Plan; 6] = [
    Plan {
        behind: &[(Church, 172.0, 109.0), (Hut, 202.0, 126.0)],
        front: &[
            (Fir, 48.0, 135.0),
            (Pine, 20.0, 122.0),
            (Cottage, 82.0, 139.0),
            (Shop, -8.0, 147.0),
            (Leafy, 360.0, 143.0),
            (Pine, 328.0, 118.0),
        ],
        board: 236.0,
        snowman: (158.0, 150.0),
    },
    Plan {
        behind: &[(Hut, 30.0, 137.0), (Church, 60.0, 114.0), (Hut, 214.0, 127.0)],
        front: &[
            (Leafy, 2.0, 141.0),
            (Shop, 96.0, 143.0),
            (Fir, 146.0, 142.0),
            (Pine, 170.0, 126.0),
            (Cottage, 334.0, 143.0),
            (Fir, 318.0, 134.0),
        ],
        board: 238.0,
        snowman: (58.0, 150.0),
    },
    Plan {
        behind: &[(Hut, 176.0, 124.0), (Church, 206.0, 108.0)],
        front: &[
            (Cottage, 6.0, 139.0),
            (Pine, 62.0, 121.0),
            (Fir, 92.0, 137.0),
            (Leafy, 124.0, 144.0),
            (Pine, 322.0, 119.0),
            (Shop, 352.0, 147.0),
        ],
        board: 240.0,
        snowman: (178.0, 150.0),
    },
    Plan {
        behind: &[(Hut, 89.0, 130.0), (Church, 241.0, 111.0), (Hut, 272.0, 128.0)],
        front: &[
            (Leafy, 7.0, 141.0),
            (Leafy, 57.0, 144.0),
            (Fir, 170.0, 138.0),
            (Cottage, 204.0, 140.0),
            (Pine, 304.0, 125.0),
            (Shop, 358.0, 144.0),
        ],
        board: 258.0,
        snowman: (114.0, 150.0),
    },
    Plan {
        behind: &[(Hut, 39.0, 129.0), (Church, 287.0, 108.0)],
        front: &[
            (Shop, 77.0, 142.0),
            (Fir, 128.0, 142.0),
            (Cottage, 165.0, 139.0),
            (Leafy, 269.0, 143.0),
            (Pine, 323.0, 123.0),
            (Fir, 361.0, 140.0),
        ],
        board: 249.0,
        snowman: (228.0, 150.0),
    },
    Plan {
        behind: &[(Church, 116.0, 106.0), (Hut, 149.0, 125.0), (Hut, 176.0, 130.0)],
        front: &[
            (Pine, 8.0, 125.0),
            (Fir, 42.0, 141.0),
            (Leafy, 110.0, 140.0),
            (Leafy, 183.0, 143.0),
            (Shop, 258.0, 142.0),
            (Cottage, 350.0, 139.0),
        ],
        board: 243.0,
        snowman: (312.0, 150.0),
    },
];

/// How far a sheet has been folded up, 0 lying to 1 standing, ready for its corners
#[derive(Clone, Copy)]
struct Fold {
    up: f32,
    lean: f32,
}
impl Fold {
    const STANDS: Fold = Fold { up: 1.0, lean: 0.0 };
    fn new(t: f32) -> Fold {
        if t >= 1.0 {
            return Fold::STANDS;
        }
        let a = t.max(0.0) * FRAC_PI_2;
        Fold { up: libm::sinf(a), lean: libm::cosf(a) }
    }
    /// A point of a sheet whose foot is at `foot`: it leans back, away from the eye
    fn at(self, x: f32, y: f32, foot: f32, z: f32) -> (f32, f32, f32) {
        let h = foot - y;
        (SPINE + (x - SPINE) * (1.0 - 0.0011 * h * self.lean), foot - h * self.up, z + 0.07 * h * self.lean)
    }
}
/// How much of the time from `a` to `a + len` has gone at `t`
fn part(t: f32, a: f32, len: f32) -> f32 {
    ((t - a) / len).clamp(0.0, 1.0)
}

/// Draws standing sheets
struct Stage<'a> {
    l: &'a mut List,
    /// Places of the sheets when the console is tilted: this times the depth
    tilt: f32,
}
impl Stage<'_> {
    /// Whole points, so that a sheet at rest is as sharp as it was printed
    fn shift(&self, z: f32) -> f32 {
        libm::roundf(self.tilt * z)
    }
    #[allow(clippy::too_many_arguments)]
    fn stand(&mut self, s: &Sprite, x: f32, y: f32, foot: f32, f: Fold, c: Rgba, z: f32) {
        let (w, h) = s.size();
        let x = x + self.shift(z);
        if f.up >= 1.0 {
            self.l.sprite(s, x, y, c, z);
        } else if f.up > 0.02 {
            let uv = (s.x as f32, s.y as f32, s.w as f32, s.h as f32);
            self.quad(s.tex, [(x, y), (x + w, y), (x, y + h), (x + w, y + h)], uv, foot, f, c, z);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn quad(&mut self, tex: Tex, at: Corners, uv: (f32, f32, f32, f32), foot: f32, f: Fold, c: Rgba, z: f32) {
        let p = at.map(|(x, y)| f.at(x, y, foot, z));
        let (u, v, w, h) = uv;
        let c = c.mix(Rgba([64, 48, 56, c.0[3]]), 0.4 * f.lean);
        self.l.quad(
            tex,
            Blend::Alpha,
            p.map(|p| (p.0, p.1)),
            [(u, v), (u + w, v), (u, v + h), (u + w, v + h)],
            [c; 4],
            p.map(|p| p.2),
        );
    }
    /// The shadow on the sheet behind, `z` its depth
    fn cast(&mut self, s: &Sprite, x: f32, y: f32, f: Fold, dark: f32, z: f32) {
        if f.up > 0.5 {
            let x = x + self.shift(z) - 4.0;
            self.l.sprite(s, x, y - 4.0, SHADE.fade(dark * (2.0 * f.up - 1.0)), z);
        }
    }
}

/// What is on the board
#[derive(Clone, Copy, PartialEq, Debug)]
enum Poster {
    /// A cover and its size
    Cover(Tex, f32),
    /// It is on its way: two papers in its colours
    Paper(Rgba, Rgba),
    /// There is none: the picture everybody gets, printed on coloured paper
    Print(Rgba),
}
/// How the name of the song fits on the sign
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Fits {
    /// Not measured yet
    #[default]
    New,
    Large,
    One,
    /// Two lines: where the first ends and the second begins
    Two(usize, usize),
    /// Too long for two lines: one that runs to its end once and comes back
    Runs,
}
#[derive(Default)]
struct Page {
    song: Option<u32>,
    weather: usize,
    plan: usize,
    title: String,
    artist: String,
    album: String,
    fits: Fits,
    /// Artist and album do not fit beside each other: one below the other, on a taller sign
    apart: bool,
    /// The name, since the sign hangs there
    name: kit::Run,
}
/// Everything else that can be seen to change
#[derive(PartialEq, Default)]
struct Seen {
    sec: u32,
    len_ms: u32,
    progress: i32,
    drive_ms: u32,
    /// 12 when the console is tilted as far as counts
    tilt: i32,
    words: &'static Words,
}
pub struct Village {
    page: Page,
    /// The weather on the page before
    before: usize,
    /// 0 to 1 while the page turns, 1 at rest
    turn: f32,
    /// Smoothed position of the progress dots.
    dots: f32,
    tilt: f32,
    poster: Option<Poster>,
    /// What the poster is pasted over, and how far
    under: Option<Poster>,
    pasted: f32,
    seen: Seen,
    /// The words of the song hang where the name does: since the last picture, and in it
    words: [bool; 2],
    new: bool,
}
impl Default for Village {
    fn default() -> Self {
        Village {
            page: Page::default(),
            before: DAY,
            turn: 1.0,
            dots: FROM,
            tilt: 0.0,
            poster: None,
            under: None,
            pasted: 1.0,
            seen: Seen::default(),
            words: [false; 2],
            new: true,
        }
    }
}
/// The progress row remains independent of the moving scenery.
const FROM: f32 = 48.0;
const WAY: f32 = 300.0;
/// The middle of the wheels: height, and places from the middle of the bus
const AXLE: f32 = 206.0;
const WHEELS: [f32; 2] = [-25.0, 22.0];
const RADIUS: f32 = 10.0;
/// While the page turns: from when to when it goes over. Before that the sheets lie down, afterwards the new ones stand up.
const OVER: (f32, f32) = (0.29, 0.71);
/// The sheets stand up in this order and lie down in the opposite one
const FAR: usize = 1;
const BEHIND: usize = 2;
const MIDDLE: usize = 3;
const FRONT: usize = 4;
const NEAR: usize = 5;
const TRAFFIC: usize = 6;
/// The sign with the name of the song, how much taller it is with four lines, and where text may stand on it
const SIGN_AT: Rect = Rect::new(12.0, 16.0, 208.0, 72.0);
const TALLER: f32 = 12.0;
const TEXT: Rect = Rect::new(24.0, 0.0, 184.0, 16.0);
/// The sign with the words of the song: in place of the other, and so wide that it covers that
pub const WORDS_AT: Rect = Rect::new(12.0, 16.0, 376.0, 98.0);
/// Between the names of artist and album
const DOT_BETWEEN: &str = " · ";

/// Colours of paper for things that have none of their own
pub fn pastel(seed: u32) -> Rgba {
    const PAPERS: [u32; 6] = [0xFFFFFF, 0xF4D8D0, 0xD6E8E4, 0xE4E0F2, 0xF2ECC8, 0xDCECCC];
    Rgba::hex(PAPERS[(seed.wrapping_mul(0x9E37_79B1) >> 16) as usize % PAPERS.len()])
}
fn poster(m: &Moment) -> Poster {
    let now = m.model.now();
    let known = now.album.and_then(|a| m.model.album(a)).map(|a| a.cover);
    match known {
        // Half its size: every point of the screen is the mean of four
        Some(Cover::Here(t)) => Poster::Cover(t, 128.0),
        _ if now.cover => Poster::Cover(Tex::COVER, 256.0),
        Some(Cover::Coming(c)) => {
            let [a, b] = c.unwrap_or([[226, 216, 196], [204, 192, 170]]);
            Poster::Paper(Rgba([a[0], a[1], a[2], 255]), Rgba([b[0], b[1], b[2], 255]))
        }
        Some(Cover::None { seed }) => Poster::Print(pastel(seed)),
        None => Poster::Print(pastel(now.id)),
    }
}

/// Each strip is one seamless sheet. Draw only its visible pieces, even
/// while turning the page. Adjacent pieces use the very same fold and depth.
impl Stage<'_> {
    fn band(&mut self, paper: &Sprite, offset: u16, y: f32, f: Fold, tint: Rgba, z: f32) {
        debug_assert!(paper.w > 0 && WIDTH % paper.w == 0 && paper.scale == 1);
        let mut start = 0;
        let mut u = offset % paper.w;
        while start < WIDTH {
            let width = (paper.w - u).min(WIDTH - start);
            let part = Sprite { x: paper.x + u, w: width, ..*paper };
            self.stand(&part, start as f32 - BEYOND, y, y + paper.h as f32, f, tint, z);
            start += width;
            u = 0;
        }
    }
}

const WIDTH: u16 = 416;
/// Six stretches of road, each one page wide. All layers meet at the end
/// of the route, including the slowest one. Compute from bounded whole
/// milliseconds so a long track never loses pixels to float precision.
const CIRCUIT: u32 = WIDTH as u32 * 6;
const PERIOD: u32 = CIRCUIT * 1000 / 8;

fn along(ms: u32, speed: u32) -> u16 {
    (((ms % PERIOD) * speed + 500) / 1000 % CIRCUIT) as u16
}

impl Village {
    /// Only the sections straddling the screen edges can be visible. Include
    /// the preceding section until the last roof and its shadow have gone.
    fn streets(&self, s: &mut Stage, offset: u16, front: bool, f: Fold, z: f32) {
        let first = self.page.plan + (offset / WIDTH) as usize;
        let shift = (offset % WIDTH) as f32;
        let print = &PRINTS[self.page.weather];
        for delta in -1..=1 {
            let dx = WIDTH as f32 * delta as f32 - shift;
            if dx < -483.0 || dx > 422.0 {
                continue;
            }
            let plan = &PLANS[((first + PLANS.len()) as isize + delta) as usize % PLANS.len()];
            let all = if front { plan.front } else { plan.behind };
            for shadow in [true, false] {
                for &(item, left, top) in all {
                    let x = left + dx;
                    let p = print.things[item as usize];
                    if x + (p.w as f32) < -16.0 || x > 416.0 {
                        continue;
                    }
                    if shadow {
                        s.cast(CASTS[item as usize], x + 2.0, top + 2.0, f, 0.34, z + 1.0);
                    } else {
                        let color = if matches!(item, Pine | Fir | Leafy) { print.tint } else { Rgba::WHITE };
                        s.stand(p, x, top, top + p.h as f32 - 5.0, f, color, z);
                    }
                }
            }
            if front && self.page.weather == SNOW {
                let (left, y) = plan.snowman;
                let x = left + dx;
                if (-40.0..416.0).contains(&x) {
                    s.cast(&SNOWMAN_CAST, x + 1.0, y + 2.0, f, 0.3, 5.0);
                    s.stand(&SNOWMAN, x, y, y + 33.0, f, Rgba::WHITE, 4.0);
                }
            }
        }
    }
}

impl Village {
    /// Everything the new page shows
    fn open(&mut self, m: &Moment, song: Option<u32>, dots: f32) {
        let now = m.model.now();
        let mix = |v: u32| v.wrapping_mul(0x9E37_79B1) >> 24;
        self.before = self.page.weather;
        self.page.song = song;
        // Two related sheets per album. Consecutive tracks alternate without
        // consulting the clock, and going back restores the same page.
        self.page.weather = if song.is_some() {
            mix(now.album.unwrap_or(now.id)) as usize % 4 + (now.id as usize & 1) * 4
        } else {
            DAY
        };
        self.page.plan = mix(now.id) as usize % PLANS.len();
        self.page.fits = Fits::New;
        self.page.title.clear();
        self.page.title.push_str(now.title);
        self.page.artist.clear();
        self.page.artist.push_str(now.artist);
        self.page.album.clear();
        self.page.album.push_str(now.album_name);
        self.page.name.begin();
        self.dots = dots;
        self.poster = Some(poster(m));
        self.pasted = 1.0;
    }
    /// 1 at rest, 0 while the page goes over
    fn up(&self) -> f32 {
        (self.turn - 0.5).abs() * 2.0
    }
    fn fold(&self, layer: usize) -> Fold {
        const LEN: f32 = 0.34;
        let first = 1.0 - 2.0 * OVER.0;
        let step = (1.0 - LEN - first) / TRAFFIC as f32;
        Fold::new(ease(part(self.up(), first + step * layer as f32, LEN)))
    }

    /// The open book: the page behind and the one in front, or both while a page goes over. `hidden`: what a sign covers
    fn book(&self, l: &mut List, flat: bool, hidden: Option<Rect>, note: Option<Rect>) {
        let now = &PRINTS[self.page.weather];
        let over = part(self.turn, OVER.0, OVER.1 - OVER.0);
        if over > 0.0 && over < 1.0 {
            let old = &PRINTS[self.before];
            half(l, old.sky, false, 0.0);
            half(l, now.sky, true, 0.0);
            // Slow, quick, slow, as a hand turns it
            let a = over * over * (3.0 - 2.0 * over) * PI;
            let (c, s) = (libm::cosf(a), libm::sinf(a));
            let edge = SPINE + (SPINE + BEYOND) * c;
            let dark = [SHADE.fade(0.45 * s), SHADE.fade(0.0), SHADE.fade(0.45 * s), SHADE.fade(0.0)];
            let far = edge + if c > 0.0 { 26.0 } else { -26.0 };
            l.quad(
                Tex::NONE,
                Blend::Alpha,
                [(SPINE, 0.0), (far, 0.0), (SPINE, 224.0), (far, 224.0)],
                [(0.0, 0.0); 4],
                dark,
                [8.0; 4],
            );
            half(l, if c > 0.0 { old.sky } else { now.sky }, c > 0.0, a);
            return;
        }
        l.blend(Blend::Solid);
        let x = -BEYOND + libm::roundf(self.lean() * 12.0);
        match (hidden, note) {
            // The sign hangs over the left page. Stop drawing the sky behind the note on the right, too.
            (Some(r), Some(n)) if n.w > 20.0 && n.x >= r.x + r.w => {
                let cut = ((n.x - x) as u16).min(WIDTH);
                around(l, now.sky, x, r, 0, cut);
                around(l, now.sky, x, n, cut, WIDTH);
            }
            (Some(r), _) => around(l, now.sky, x, r, 0, WIDTH),
            (None, _) => l.stretch(now.sky, Rect::new(x, 0.0, WIDTH as f32, HINGE), Rgba::WHITE, 12.0),
        }
        if flat {
            for right in [false, true] {
                let (at, uv) = floor(right, SPINE + if right { SPINE + BEYOND } else { -SPINE - BEYOND }, 1.0);
                l.quad(FLOOR.tex, Blend::Solid, at, uv, [Rgba::WHITE; 4], [12.0, 12.0, 0.0, 0.0]);
            }
        }
        l.blend(Blend::Alpha);
    }
    /// The words of the song are shown over this scene. True when their sign hangs in this picture already.
    pub fn words(&mut self) -> bool {
        self.words[0] = true;
        self.words[1]
    }
    /// The same place without houses and roads, for the boards with the answers
    pub fn behind(&self, l: &mut List) {
        let print = &PRINTS[self.page.weather];
        self.book(l, true, None, None);
        let mut s = Stage { l, tilt: self.lean() };
        for (i, y, z) in [(0, 134.0, 9.0), (1, 166.0, 7.0)] {
            s.stand(print.hills[i], -BEYOND, y, 0.0, Fold::STANDS, print.tint, z);
        }
    }
    fn lean(&self) -> f32 {
        self.seen.tilt as f32 / 72.0
    }

    fn hung(&self, s: &mut Stage) {
        let up = ease(part(self.up(), 1.0 - 2.0 * OVER.0, 0.5));
        let y = libm::roundf(-130.0 * (1.0 - up));
        let all = PRINTS[self.page.weather].hung;
        // What hangs out from under the sign hangs lower when that is taller
        let more = self.sign_at().h - SIGN_AT.h;
        let low = |h: &Hung| h.3 + y + if h.2 < SIGN_AT.x + SIGN_AT.w { more } else { 0.0 };
        for h in all {
            s.l.rect(Rect::new(h.2 + h.4 + s.shift(h.5), 0.0, 1.0, low(h) + 5.0), STRING, h.5);
        }
        for h in all {
            s.cast(h.1, h.2 + 2.0, low(h) + 3.0, Fold::STANDS, 0.30, 12.0);
        }
        for h in all {
            s.stand(h.0, h.2, low(h), 0.0, Fold::STANDS, Rgba::WHITE, h.5);
        }
    }
    fn board(&self, s: &mut Stage, f: Fold) {
        const Y: f32 = 79.0;
        const SIDE: f32 = 64.0;
        let (x, foot, z) = (PLANS[self.page.plan].board, Y + 82.0, 4.0);
        if f.up > 0.5 {
            let alpha = (2.0 * f.up - 1.0).min(1.0);
            for left in [x + 14.0, x + 70.0] {
                let (end, low, depth) = f.at(left + s.shift(z), Y + 6.0, foot, z);
                s.l.rect(Rect::new(end, 0.0, 1.0, low), STRING.fade(alpha), depth);
            }
        }
        s.stand(&BOARD, x, Y, foot, f, Rgba::WHITE, z);
        let (x, y) = (x + 10.0 + s.shift(z), Y + 10.0);
        let square = |y0: f32, y1: f32| [(x, y0), (x + SIDE, y0), (x, y1), (x + SIDE, y1)];
        let mut paste = |p: Poster, a: f32| match p {
            Poster::Cover(t, n) => s.quad(t, square(y, y + SIDE), (0.0, 0.0, n, n), foot, f, Rgba::WHITE.fade(a), z),
            Poster::Paper(top, low) => {
                let k = y + 42.0;
                s.quad(Tex::NONE, square(y, k), (0.0, 0.0, 0.0, 0.0), foot, f, top.fade(a), z);
                s.quad(Tex::NONE, square(k, y + SIDE), (0.0, 0.0, 0.0, 0.0), foot, f, low.fade(a), z);
            }
            Poster::Print(c) => {
                let uv = (POSTER.x as f32, POSTER.y as f32, POSTER.w as f32, POSTER.h as f32);
                s.quad(POSTER.tex, square(y, y + SIDE), uv, foot, f, c.fade(a), z);
            }
        };
        if let Some(p) = self.under.filter(|_| self.pasted < 1.0) {
            paste(p, 1.0);
        }
        if let Some(p) = self.poster {
            paste(p, self.pasted);
        }
    }
    fn bus(&self, s: &mut Stage, f: Fold) {
        let ms = self.seen.drive_ms;
        let drift = core::f32::consts::TAU * (ms % 13000) as f32 / 13000.0;
        let x = 144.0 + libm::roundf(33.0 * libm::sinf(drift)) * 0.25;
        s.cast(&BUS_CAST, x - 51.0, AXLE - 49.0, f, 0.36, 1.0);
        s.stand(&BUS, x - 53.0, AXLE - 52.0, AXLE + 9.0, f, Rgba::WHITE, 0.0);
        // One circumference of a 10 px wheel at 48 px per second.
        let angle = core::f32::consts::TAU * (ms % 1309) as f32 / 1309.0;
        let (sin, cos) = libm::sincosf(angle + x / RADIUS);
        let half = WHEEL.w as f32 / 4.0;
        for w in WHEELS {
            let p = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
                .map(|(a, b)| (x + w + half * (a * cos - b * sin), AXLE + half * (a * sin + b * cos)));
            let uv = (WHEEL.x as f32, WHEEL.y as f32, WHEEL.w as f32, WHEEL.h as f32);
            s.quad(WHEEL.tex, p, uv, AXLE + 9.0, f, Rgba::WHITE, 0.0);
        }
    }

    /// The front edge of the book: where the song is, and how long it lasts
    fn edge(&self, l: &mut List, t: &mut Type) {
        l.sprite(&STRIP, -BEYOND, 216.0, Rgba::WHITE, 0.0);
        if self.page.song.is_none() {
            return;
        }
        let x = self.seen.progress as f32 / 4.0;
        for i in 0..41 {
            let at = FROM + WAY / 40.0 * i as f32;
            l.sprite(if at <= x + 0.5 { &DOT_PAST } else { &DOT }, libm::roundf(at) - 3.0, 226.0, Rgba::WHITE, 0.0);
        }
        // Hours need smaller figures to stay beside the way
        let (f, y) = if self.seen.len_ms < 3_600_000 { (Font::Body, 222.0) } else { (Font::Small, 223.0) };
        t.draw(l, f, 9.0, y, FAINT, &time(self.seen.sec * 1000));
        t.draw_in(l, f, Rect::new(352.0, y, 40.0, 14.0), Align::Right, FAINT, &length(self.seen.len_ms));
    }
    /// Where the sign with the name of the song hangs
    fn sign_at(&self) -> Rect {
        let up = ease(part(self.up(), 1.0 - 2.0 * OVER.0, 0.5));
        let r = Rect { h: SIGN_AT.h + if self.page.apart { TALLER } else { 0.0 }, ..SIGN_AT };
        r.moved(0.0, libm::roundf(-(r.y + r.h + 6.0) * (1.0 - up)))
    }
    /// How the names of a new page are set
    fn measure(&mut self, t: &mut Type) {
        let p = &mut self.page;
        if p.fits != Fits::New {
            return;
        }
        let room = TEXT.w as i32;
        p.fits = if 2 * t.width(Font::Body, &p.title) <= room {
            Fits::Large
        } else {
            match &even(t, Font::Title, &p.title, TEXT.w, 3)[..] {
                [a, b] => Fits::Two(a.end, b.start),
                [_, _, ..] => Fits::Runs,
                _ => Fits::One,
            }
        };
        p.apart = !p.artist.is_empty()
            && !p.album.is_empty()
            && [&p.artist[..], DOT_BETWEEN, &p.album].iter().map(|s| t.width(Font::Body, s)).sum::<i32>() > room;
    }
    fn sign(&mut self, l: &mut List, t: &mut Type) {
        let r = self.sign_at();
        hang(l, r);
        if r.y + r.h <= 0.0 {
            return;
        }
        let p = &mut self.page;
        let y = r.y - SIGN_AT.y;
        let line = |y0: f32| Rect::new(TEXT.x, y0 + y, TEXT.w, TEXT.h);
        if p.song.is_none() {
            return t.draw_in(l, Font::Title, line(46.0), Align::Middle, INK, self.seen.words.not_playing);
        }
        if t.large {
            let r = Rect { h: r.h - 18.0, ..line(26.0) };
            let now = crate::Now { title: &p.title, artist: &p.artist, album_name: &p.album, ..crate::Now::default() };
            let (_, wait) = crate::build::told(l, t, r, r.w, Align::Middle, [INK, NOTE, NOTE], &now, p.name.since);
            return p.name.drawn(wait);
        }
        // Tops of the lines: title, artist, album
        let [top, artist, album] = match (p.fits, p.apart) {
            (Fits::Two(..), false) => [27.0, 66.0, 66.0],
            (Fits::Two(..), true) => [28.0, 65.0, 79.0],
            (Fits::Large | Fits::New, false) => [29.0, 62.0, 62.0],
            (Fits::Large | Fits::New, true) => [29.0, 62.0, 76.0],
            (_, false) => [36.0, 62.0, 62.0],
            (_, true) => [35.0, 59.0, 73.0],
        };
        match p.fits {
            Fits::Two(a, b) => {
                t.draw_in(l, Font::Title, line(top), Align::Middle, INK, &p.title[..a]);
                t.draw_in(
                    l,
                    Font::Title,
                    line(top + 18.0),
                    Align::Middle,
                    INK,
                    &turn::line(&p.title, b..p.title.len()),
                );
            }
            Fits::Large | Fits::New => {
                let x = TEXT.x + TEXT.w / 2.0 - t.width(Font::Body, &p.title) as f32;
                t.twice(l, Font::Body, x, top + y, INK, &p.title);
            }
            Fits::One => t.draw_in(l, Font::Title, line(top), Align::Middle, INK, &p.title),
            Fits::Runs => {
                let wait = kit::text(l, t, Font::Title, line(top), Align::Left, INK, &p.title, p.name.since);
                p.name.drawn(wait);
            }
        }
        if p.apart || p.artist.is_empty() || p.album.is_empty() {
            t.draw_in(l, Font::Body, line(artist), Align::Middle, NOTE, &p.artist);
            t.draw_in(l, Font::Body, line(album), Align::Middle, NOTE, &p.album);
        } else {
            let names = [&p.artist[..], DOT_BETWEEN, &p.album];
            let all: i32 = names.iter().map(|s| t.width(Font::Body, s)).sum();
            let from = TEXT.x + (TEXT.w - all as f32) / 2.0;
            names.iter().fold(from, |x, s| t.draw(l, Font::Body, x, artist + y, NOTE, s));
        }
    }
}
/// A sheet of the background without the part that the sign `r` in front of it hides from both eyes
fn around(l: &mut List, s: &Sprite, x: f32, r: Rect, left: u16, right: u16) {
    let z = 12.0;
    // Each eye sees the sheet moved by half its depth, and the picture may lie at half points then
    let (dx, dy) = (z / 2.0 + 4.0, 6.0);
    let (w, h) = (WIDTH, s.h);
    let clamp = |v: f32, most: u16| (libm::roundf(v).max(0.0) as u16).min(most);
    let (x0, x1) = (clamp(r.x + dx - x, w), clamp(r.x + r.w - dx - x, w));
    let (y0, y1) = (clamp(r.y + dy, h), clamp(r.y + r.h - dy, h));
    for (a, b, c, d) in [(0, 0, w, y0), (0, y0, x0, y1), (x1, y0, w, y1), (0, y1, w, h)] {
        let (a, c) = (a.max(left), c.min(right));
        if c > a && d > b {
            let u = |v: u16| s.x as f32 + v as f32 * (s.w as f32 / w as f32);
            let v = |y: u16| (s.y + y) as f32;
            let p = |i: u16, j: u16| (x + i as f32, j as f32);
            l.quad(
                s.tex,
                Blend::Solid,
                [p(a, b), p(c, b), p(a, d), p(c, d)],
                [(u(a), v(b)), (u(c), v(b)), (u(a), v(d)), (u(c), v(d))],
                [Rgba::WHITE; 4],
                [z; 4],
            );
        }
    }
}
/// A card on two threads from above, with its shadow far behind
pub fn hang(l: &mut List, r: Rect) {
    if r.y + r.h <= 0.0 {
        return;
    }
    // Of its shadow only what can be seen below and beside it
    let (cast, foot) = (Rect::new(r.x - 1.0, r.y + 1.0, r.w + 8.0, r.h + 8.0), r.y + r.h - 6.0);
    for part in [
        Rect::new(0.0, foot, 400.0, 20.0),
        Rect::new(0.0, 0.0, r.x + 8.0, foot),
        Rect::new(r.x + r.w - 8.0, 0.0, 24.0, foot),
    ] {
        l.clip(Some(part));
        l.nine(&SIGN_CAST, cast, SHADE.fade(0.32), 6.0);
    }
    l.clip(None);
    for x in [r.x + 24.0, r.x + r.w - 24.0] {
        l.rect(Rect::new(x, 0.0, 1.0, r.y + 6.0), STRING, 0.0);
    }
    l.nine(&SIGN, r, CREAM, 0.0);
}
type Corners = [(f32, f32); 4];
/// One half of the page in front, from the fold to `edge`: corners on the screen and in the picture
fn floor(right: bool, edge: f32, grow: f32) -> (Corners, Corners) {
    let (y0, y1) = (HINGE, HINGE + FLOOR.h as f32);
    let far = |y: f32| 112.0 + (y - 112.0) * grow;
    let (x, y, w, h) = (FLOOR.x as f32, FLOOR.y as f32, FLOOR.w as f32 / 2.0, FLOOR.h as f32);
    let (u0, u1) = if right { (x + w, x + 2.0 * w) } else { (x + w, x) };
    ([(SPINE, y0), (edge, far(y0)), (SPINE, y1), (edge, far(y1))], [(u0, y), (u1, y), (u0, y + h), (u1, y + h)])
}
/// One half of the open book. `a`: how far this leaf has been turned from the right to the left, in radians
fn half(l: &mut List, sky: &Sprite, right: bool, a: f32) {
    let s = libm::sinf(a);
    let reach = (SPINE + BEYOND) * if a > 0.0 { libm::cosf(a).abs() } else { 1.0 };
    let edge = if right { SPINE + reach } else { SPINE - reach };
    let grow = 1.0 + 0.10 * s;
    let c = [Rgba::WHITE.mix(SHADE, 0.10 * s), Rgba::WHITE.mix(SHADE, 0.34 * s)];
    let c = [c[0], c[1], c[0], c[1]];
    let (z, near) = (12.0, 12.0 - 13.0 * s);
    let far = |y: f32| 112.0 + (y - 112.0) * grow;
    let (x, y, w, h) = (sky.x as f32, sky.y as f32, sky.w as f32 / 2.0, sky.h as f32);
    let (u0, u1) = if right { (x + w, x + 2.0 * w) } else { (x + w, x) };
    let at = [(SPINE, 0.0), (edge, far(0.0)), (SPINE, HINGE), (edge, far(HINGE))];
    l.quad(sky.tex, Blend::Solid, at, [(u0, y), (u1, y), (u0, y + h), (u1, y + h)], c, [z, near, z, near]);
    let (at, uv) = floor(right, edge, grow);
    l.quad(FLOOR.tex, Blend::Solid, at, uv, c, [z, near, 0.0, near.min(0.0)]);
}

impl Scene for Village {
    fn group(&self) -> u16 {
        art::BOOK
    }
    fn step(&mut self, m: &Moment) -> bool {
        let now = m.model.now();
        let song = (now.state != Playing::Nothing).then_some(now.id);
        // Position dots still follow a seek when animations are disabled.
        let ms = if m.still() { now.ms / 1000 * 1000 } else { now.ms };
        let place = if now.len_ms > 0 { (ms as f32 / now.len_ms as f32).min(1.0) } else { 0.0 };
        let goal = FROM + WAY * place;
        let mut moves = self.turn < 1.0;
        if self.new {
            self.new = false;
            moves = true;
            self.open(m, song, goal);
        } else if song != self.page.song && self.turn >= OVER.1 {
            // From wherever the sheets are on their way up
            self.turn = 1.0 - self.turn;
            moves = true;
        }
        if self.turn < 1.0 {
            let was = self.turn;
            self.turn = (was + m.dt / TURN).min(1.0);
            if was <= OVER.0 && self.turn > OVER.0 {
                self.open(m, song, goal);
            }
        }
        let here = song == self.page.song;
        if here {
            let (way, most) = (goal - self.dots, 480.0 * m.dt);
            self.dots =
                if way.abs() < 1.0 || m.still() { goal } else { self.dots + (way * 7.0 * m.dt).clamp(-most, most) };
            let p = Some(poster(m));
            if p != self.poster {
                self.under = self.poster;
                self.poster = p;
                self.pasted = 0.0;
            }
        }
        if self.turn >= 1.0 && !self.words[1] {
            moves |= self.page.name.step(m.run());
        }
        if self.pasted < 1.0 {
            self.pasted = (self.pasted + m.dt / 0.15).min(1.0);
            moves = true;
        }
        self.tilt += (m.tilt.0.clamp(-1.0, 1.0) * 12.0 - self.tilt) * (8.0 * m.dt).min(1.0);
        let tilt = if (self.tilt - self.seen.tilt as f32).abs() > 0.8 {
            libm::roundf(self.tilt) as i32
        } else {
            self.seen.tilt
        };
        let seen = Seen {
            // The old page keeps its times until it has gone over
            sec: if here { now.ms / 1000 } else { self.seen.sec },
            len_ms: if here { now.len_ms } else { self.seen.len_ms },
            progress: libm::roundf(self.dots * 4.0) as i32,
            drive_ms: if !here {
                self.seen.drive_ms
            } else if m.still() {
                0
            } else {
                now.ms
            },
            tilt,
            words: m.model.words(),
        };
        moves |= seen != self.seen || self.words[0] != self.words[1];
        self.seen = seen;
        moves
    }
    fn rest(&self) -> u32 {
        self.page.name.rest()
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.draw_under(m, l, t, None);
    }
    fn draw_under(&mut self, _m: &Moment, l: &mut List, t: &mut Type, note: Option<Rect>) {
        let print = &PRINTS[self.page.weather];
        let plan = &PLANS[self.page.plan];
        let nothing = self.page.song.is_none();
        self.measure(t);
        self.words = [false, self.words[0]];
        self.page.name.hidden();
        let sign = if self.words[1] { WORDS_AT } else { self.sign_at() };
        self.book(l, nothing || self.turn < 1.0, Some(sign), note);
        let tilt = self.lean();
        if !nothing && self.up() > 1.0 - 2.0 * OVER.0 {
            let mut s = Stage { l, tilt };
            if !self.words[1] {
                // The words would hide all of it
                self.hung(&mut s);
            }
            let tick = self.seen.drive_ms;
            // The camera rides the bus. Distant houses drift slowly, the posts,
            // road paint and rain pass the wheels, the verge passes fastest.
            let ridge = along(tick, 8);
            let hamlet = along(tick, 16);
            let lane = along(tick, 24);
            let bank = along(tick, 32);
            let road = along(tick, 48);
            s.band(print.hills[0], ridge, 117.0, self.fold(FAR), print.tint, 7.0);
            self.streets(&mut s, hamlet, false, self.fold(BEHIND), 6.0);
            s.band(print.hills[1], hamlet, 147.0, self.fold(MIDDLE), print.tint, 5.0);
            let front = self.fold(FRONT);
            self.streets(&mut s, lane, true, front, 4.0);
            s.cast(&BOARD_CAST, plan.board + 2.0, 82.0, front, 0.34, 6.0);
            self.board(&mut s, front);
            let near = self.fold(NEAR);
            s.band(print.hills[2], bank, 176.0, near, print.tint, 3.0);
            let pos = (road % (WIDTH * 2)) as f32;
            let stop = if pos > 480.0 { 372.0 + 2.0 * WIDTH as f32 - pos } else { 372.0 - pos };
            if (-42.0..420.0).contains(&stop) {
                s.cast(&STOP_CAST, stop + 2.0, 138.0, near, 0.34, 4.0);
                s.stand(&STOP, stop, 136.0, 207.0, near, Rgba::WHITE, 2.0);
            }
            s.band(print.road, road, 193.0, near, print.tint, 1.0);
            if self.page.weather == RAIN {
                for (start, puddle) in [(22.0, &PUDDLE), (158.0, &PUDDLE_SMALL), (262.0, &PUDDLE)] {
                    let x = start - (road % WIDTH) as f32;
                    for at in [x, x + WIDTH as f32] {
                        if at > -(puddle.w as f32 + BEYOND) && at < 400.0 + BEYOND {
                            s.stand(puddle, at, 201.0, 222.0, near, Rgba::WHITE, 1.0);
                        }
                    }
                }
            }
            let f = self.fold(TRAFFIC);
            self.bus(&mut s, f);
            s.band(print.grass, along(tick, 64), 206.0, f, print.tint, -2.0);
        }
        self.edge(l, t);
        if self.words[1] {
            hang(l, WORDS_AT);
        } else {
            self.sign(l, t);
        }
    }
}
mod town;

#[cfg(test)]
mod tests;
