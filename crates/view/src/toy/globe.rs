// SPDX-License-Identifier: MIT
//! The snow globe. Rules and movement: `crates/toys/src/globe.rs`. Shapes and colours: art/globe.
//! It stands on the mat. The lower screen looks at the foot with its key, the upper one at all of it from a little above.
use super::{
    room::{self, Hold, Spring, METAL, PAINT, PANE, PLASTIC},
    stage::{Easel, Noted, Stage, Thing, Voice},
    stickers::Stickers,
    turn::{self, Solid},
    Toy,
};
use crate::{
    art::{globe as art, globe_snd as snd},
    scene::Moment,
    words::Words,
    Intent,
};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::f32::consts::{FRAC_PI_2, PI};
use ft_draw::{mat::sin_cos, Blend, Look, Mat, Rgba, Sprite, Tex, Upload};
use ft_toys::{
    body::Motion,
    globe::{self as rules, on_base, KEY, STAND, STOOD},
    phys::globe::{comb_file, Pluck, TEETH},
    Event, Sound,
};

/// Measures in cm, as in art/globe/make.py
const GLASS: f32 = 3.0;
const FOOT: f32 = 3.15;
const STANDS: f32 = -4.6;
/// Water is a lens: what floats in it seems so much larger than the rules have it.
const LENS: f32 = 1.09;
/// The front of the foot, where the key is, and the lower screen: its distance there and where it shows the key
const FRONT: f32 = -3.4;
const SPOT: (f32, f32) = (160.0, 168.0);
const CM: f32 = 33.0;
const TIP: f32 = -1.33;
/// How far the lower eye is from it, and how much less to the front
const FAR: f32 = 26.2;
const BEFORE: f32 = 3.3;
/// Where the snowman stands on the platform, its turn, and how high a sticker is in its place
const MAN: ([f32; 3], f32) = ([0.66, -1.16, -1.97], -0.244);
const HIGH: f32 = 2.0;
/// The next one beside it, on the left; the one before on the right, mirrored: its lower edge on the mat, its turn, its size, and
/// where a finger finds it on the lower screen
const LEANS: ([f32; 2], f32, f32) = ([-2.85, -2.75], -0.55, 1.7);
const FIND: [f32; 4] = [34.0, 136.0, 96.0, 214.0];
/// From here on, seen from above, the glass hides the foot instead of standing behind its edge.
const ABOVE: f32 = 0.68;
/// Half of the picture of its shade, and where the middle of that lies: it falls away from the light
const SHADES: (f32, f32) = (5.52, 5.19);
const SHADED: [f32; 3] = [0.77, -0.44, 0.0];
/// What hides the snow behind it, on the platform. The walls of the house: middle, half of its size, sine and cosine of its turn.
/// The rest are balls: middle and square of the radius. Fitted to the mesh of the town: seen from both screens, at any turn, 3 in 100
/// lying flakes shine through it and 2 are missing.
const WALLS: ([f32; 3], [f32; 3], (f32, f32)) = ([-0.50, 0.36, -1.30], [1.025, 0.78, 0.86], (0.3090, 0.9511));
const HIDES: [([f32; 3], f32); 9] = [
    ([-0.67, 0.44, -0.29], 1.834),
    ([1.49, 0.41, -1.08], 0.707),
    ([1.27, 0.54, -0.15], 0.331),
    ([1.45, 0.51, 0.59], 0.021),
    ([-1.47, -1.17, -1.16], 0.044),
    ([0.48, 1.71, -1.28], 0.474),
    ([0.69, -1.19, -1.57], 0.242),
    ([0.82, -1.01, -0.89], 0.233),
    ([-1.27, -0.94, -1.68], 0.229),
];
/// Painted walls stand upright in water that is full of light from all sides.
const RESIN: Look = Look { around: [0.70, 0.72, 0.73], key_rgb: [0.44, 0.42, 0.38], ..PLASTIC };
/// The windows, with a lamp behind them
const LAMP: Look =
    Look { around: [1.0; 3], key_rgb: [0.0; 3], fill_rgb: [0.0; 3], shine: 0.0, room: Tex::NONE, ..PLASTIC };
/// The foot in the light that comes back from the mat: lacquer with brass on it
const LACQUER: Look = Look { shine: 0.40, power: 30.0, mirror: 0.50, facing: 0.12, ..PAINT };
const SHINY: Look = Look { shine: 0.75, power: 22.0, mirror: 0.6, facing: 0.6, ..METAL };
const CLEAR: Look = Look { shine: 0.75, power: 90.0, mirror: 0.55, facing: 0.10, ..PANE };

/// A printed sticker in water that is full of light, the same from both sides
const PRINT: Look = Look { around: [0.93, 0.94, 0.94], ..LAMP };

/// Its rules, and the name of the sticker inside: its place, `c` or `d`, and its file (`stickers.rs`)
type Globe = Noted<rules::Globe, String>;

/// Two tunes for eighteen teeth, a step and a tone (0 is c'') each: Stille Nacht (Gruber, 1818), Jingle Bells (Pierpont, 1857), our own setting
type Tune = (&'static [(u16, i8)], u16, f32);
#[rustfmt::skip]
const TUNES: [Tune; rules::SONGS as usize] = [
    (&[(0, -12), (0, 7), (4, 0), (6, 9), (8, 7), (12, -12), (12, 4), (16, 0), (24, -12), (24, 7), (28, 0), (30, 9), (32, 7), (36, -12), (36, 4), (40, 0), (48, -5), (48, 14), (52, -1), (56, 14), (60, -5), (60, 11), (64, -1), (72, -12), (72, 12), (76, 0), (80, 12), (84, -12), (84, 7), (88, 0), (96, -7), (96, 9), (100, 0), (104, 9), (108, -7), (108, 12), (112, 0), (114, 11), (116, 9), (120, -12), (120, 7), (124, 0), (126, 9), (128, 7), (132, -12), (132, 4), (136, 0), (144, -7), (144, 9), (148, 0), (152, 9), (156, -7), (156, 12), (160, 0), (162, 11), (164, 9), (168, -12), (168, 7), (172, 0), (174, 9), (176, 7), (180, -12), (180, 4), (184, 0), (192, -5), (192, 14), (196, -1), (200, 14), (204, -5), (204, 17), (208, -1), (210, 14), (212, 11), (216, -12), (216, 12), (220, 0), (228, -12), (228, 16), (232, 0), (240, -12), (240, 12), (244, 0), (246, 7), (248, 4), (252, -5), (252, 7), (256, -1), (258, 5), (260, 2), (264, -12), (264, 0)], 288, 7.2),
    (&[(0, -12), (0, 4), (4, 4), (8, -5), (8, 4), (16, -12), (16, 4), (20, 4), (24, -5), (24, 4), (32, -12), (32, 4), (36, 7), (40, -5), (40, 0), (46, 2), (48, -12), (48, 4), (56, -5), (64, -7), (64, 5), (68, 5), (72, -7), (72, 5), (78, 5), (80, -12), (80, 5), (84, 4), (88, -12), (88, 4), (94, 4), (96, -5), (96, 4), (100, 2), (104, -5), (104, 2), (108, 4), (112, -5), (112, 2), (120, -5), (120, 7), (128, -12), (128, 4), (132, 4), (136, -5), (136, 4), (144, -12), (144, 4), (148, 4), (152, -5), (152, 4), (160, -12), (160, 4), (164, 7), (168, -5), (168, 0), (174, 2), (176, -12), (176, 4), (184, -5), (192, -7), (192, 5), (196, 5), (200, -7), (200, 5), (206, 5), (208, -12), (208, 5), (212, 4), (216, -12), (216, 4), (222, 4), (224, -5), (224, 7), (228, 7), (232, -5), (232, 5), (236, 2), (240, -12), (240, 0)], 256, 10.5),
];

/// The town as an eye sees it that is far away in the direction `to`, both as the platform sees them
struct Town {
    to: [f32; 3],
    /// 1 by how fast a ray to the eye goes from wall to wall, and what it takes from the middle of the house to each
    one: [f32; 3],
    half: [f32; 3],
}
impl Town {
    fn new(to: [f32; 3]) -> Town {
        let (_, half, (s, c)) = WALLS;
        let way = [to[0] * c + to[1] * s, to[1] * c - to[0] * s, to[2]];
        let one = way.map(|w| 1.0 / if w.abs() < 1e-4 { 1e-4 } else { w });
        Town { to, one, half: [0, 1, 2].map(|i| half[i] * one[i].abs()) }
    }
    /// Is it before `p`?
    fn hides(&self, p: [f32; 3]) -> bool {
        let (middle, _, (s, c)) = WALLS;
        let d = [0, 1, 2].map(|i| p[i] - middle[i]);
        let d = [d[0] * c + d[1] * s, d[1] * c - d[0] * s, d[2]];
        // where the ray to the eye is between each two walls
        let (mut from, mut till) = (0.0f32, f32::MAX);
        for i in 0..3 {
            let mid = -d[i] * self.one[i];
            (from, till) = (from.max(mid - self.half[i]), till.min(mid + self.half[i]));
        }
        let to = self.to;
        from < till
            || HIDES.iter().any(|(m, r2)| {
                let d = [m[0] - p[0], m[1] - p[1], m[2] - p[2]];
                let along = d[0] * to[0] + d[1] * to[1] + d[2] * to[2];
                along > 0.0 && d[0] * d[0] + d[1] * d[1] + d[2] * d[2] - along * along < *r2
            })
    }
}
/// As many as there are in the water
const FLAKES: usize = 96;
/// A flake before the eye: its place on the screen, half as wide as it is, whether the town hides it
type Flake = ((f32, f32, f32), f32, bool);

/// What only the eye sees
#[derive(Default)]
pub struct Scene {
    /// The tune on the cylinder, and the tone of each tooth
    song: Option<u8>,
    tone: [i8; TEETH as usize],
    /// How high the sound is that was asked for last, and what makes no two plucks alike
    high: f32,
    pins: u8,
    /// Set down on the table, it gives way a little.
    down: Spring,
    stickers: Stickers,
    /// `figure` of the rules, as far as it is done
    figure: Option<u8>,
    /// A hand has turned it: what stands beside it is no longer at its place on the lower screen.
    turned: bool,
    /// What stands in its place and what waits outside: 0 they stand, 1 they are gone, to be changed
    off: f32,
}
/// A picture that always faces the eye
fn square(e: &mut Easel, f: Sprite, (x, y, deep): (f32, f32, f32), half: f32, c: Rgba) {
    let (u, v, w, h) = (f.x as f32, f.y as f32, f.w as f32, f.h as f32);
    let at = [(x - half, y - half), (x + half, y - half), (x - half, y + half), (x + half, y + half)];
    e.l.quad(f.tex, Blend::Alpha, at, [(u, v), (u + w, v), (u, v + h), (u + w, v + h)], [c; 4], [deep; 4]);
}
/// 0 it stands, 1 it is upside down
fn over(r: &Globe) -> f32 {
    let t = (r.view().angle / PI).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// How it is turned over, and how high it has to be held so that nothing touches the table
fn held(r: &Globe) -> (f32, f32) {
    let a = over(r) * PI;
    let (s, c) = sin_cos(a);
    let low = (-STANDS * c + FOOT * s).max(GLASS);
    (a, low + STANDS + 0.5 * s + 0.7 * over(r))
}
/// In the drawer it lies on its back, 1, and it stands up, 0, while the eye that looks straight down goes to where the hand holds it.
fn lying(e: &Easel) -> f32 {
    if e.mat {
        return 0.0;
    }
    // as evenly as the eye goes down to it: nothing of its underside comes into sight on the way
    (1.0 - e.down() / if e.lower { -TIP - 0.1 } else { 1.0 }).max(0.0)
}
impl Scene {
    fn flakes(&self, r: &Globe, e: &Easel, at: &Mat) -> [Flake; FLAKES] {
        let s = r.view();
        let (sin, cos) = sin_cos(s.platform);
        // where the eye is, as the turned glass sees it
        let on = e.eye.before(at);
        let far = on.point([0.0; 3]);
        let axis = |k: usize| {
            let mut p = [0.0; 3];
            p[k] = 1.0;
            let q = on.point(p);
            -(0..3).map(|i| (q[i] - far[i]) * far[i]).sum::<f32>()
        };
        let to = [axis(0), axis(1), axis(2)];
        let long = libm::sqrtf(to.iter().map(|v| v * v).sum::<f32>());
        let to = to.map(|v| v / long);
        let town = Town::new([to[0] * cos + to[1] * sin, to[1] * cos - to[0] * sin, to[2]]);
        let zoom = e.eye.zoom() / long;
        let wide = [0.10, 0.08, 0.07, 0.055].map(|w| zoom * w);
        core::array::from_fn(|i| {
            let [x, h, z] = s.snow.p[i].map(|v| v as f32 * (LENS / 65536.0));
            let q = [x, -z, h];
            let hidden = town.hides([q[0] * cos + q[1] * sin, q[1] * cos - q[0] * sin, h]);
            (e.eye.spot(&on, q), wide[i & 3], hidden)
        })
    }
    /// Those behind the town before it is painted, the others after it
    fn snow(&self, all: &[Flake; FLAKES], e: &mut Easel, behind: bool) {
        let white = if behind { Rgba([206, 220, 220, 235]) } else { Rgba([246, 249, 252, 255]) };
        for &(at, half, _) in all.iter().filter(|f| f.2 == behind) {
            square(e, art::FLAKE, at, half, white);
        }
    }
    /// The bubble that was left when the globe was filled
    fn air(&self, r: &Globe, e: &mut Easel, at: &Mat) {
        let [x, h, z] = r.view().snow.bubble.map(|v| v * LENS);
        let on = e.eye.before(at);
        let far = -on.point([x, -z, h])[2];
        let (x, y, deep) = e.eye.spot(&on, [x, -z, h]);
        square(e, art::AIR, (x, y, deep), e.eye.zoom() * 0.17 / far, Rgba::WHITE);
    }
    /// The snowman, or a sticker in its place. In the drawer it is always the snowman, as in its picture there.
    fn figure(&self, e: &mut Easel, town: &Mat, lies: f32) {
        let (some, tex) = self.stickers.inside();
        let man = if some { (2.0 * lies - 1.0).max(0.0) } else { 1.0 - self.off };
        // out of the snow, and back into it
        let out = |up: f32| *town * Mat::moved(0.0, 0.0, 1.6 * (up - 1.0));
        if man > 0.0 {
            e.mesh(art::MAN, art::ATLAS, &out(man));
        }
        if let (Some(tex), true) = (tex, lies < 0.5) {
            let ([x, y, z], turn) = MAN;
            let up = (1.0 - self.off).min(1.0 - 2.0 * lies);
            e.look(PRINT);
            let at = out(up) * Mat::moved(x, y, z) * Mat::turn_z(turn);
            e.l.mesh(art::STICKER, 1, tex, &(at * Mat::scale(HIGH, HIGH, HIGH)), Rgba::WHITE);
            e.look(RESIN);
        }
    }
    /// The next one leans at the foot, and on the other side the one before. The snowman stands there when it is his turn. `shade`:
    /// their shadows, or after the foot the things themselves
    fn waits(&self, e: &mut Easel, shade: bool) {
        for (side, who) in [(1.0, self.stickers.next()), (-1.0, self.stickers.before())] {
            let Some(tex) = who else { continue };
            let ([x, y], turn, big) = LEANS;
            // whoever takes it lifts it
            let (up, there) = (0.9 * self.off, 1.0 - self.off);
            let at = Mat::moved(x * side, y, 0.0) * Mat::turn_z(turn * side);
            if shade {
                let flat = at * Mat::scale(1.0, 0.45, 1.0);
                let half = 0.95 * big;
                e.shadow(&art::STICKER_SHADE, (half, half), &flat, Self::MAT + 0.002, up, 0.5 * there);
                continue;
            }
            let at = at * Mat::moved(0.0, 0.0, STANDS + up);
            if let Some(tex) = tex {
                e.look(PRINT);
                let on = at * Mat::turn_x(-0.30) * Mat::scale(big, big, big);
                e.l.mesh(art::STICKER, 1, tex, &on, Rgba::WHITE.fade(there));
            } else if there > 0.5 {
                // his foot in the middle of the place, as he stands in the town
                let ([x, y, z], _) = MAN;
                e.look(PAINT);
                e.mesh(art::MAN, art::ATLAS, &(at * Mat::moved(-x, -y, -z)));
            }
        }
    }
    /// The eye sees the far edge of the mat: there it goes over into the room.
    fn edge(&self, e: &mut Easel) {
        let on = e.eye.before(&Mat::ONE);
        let p =
            [(-30.0, 24.3), (30.0, 24.3), (-30.0, 13.0), (30.0, 13.0)].map(|(x, y)| e.eye.spot(&on, [x, y, STANDS]));
        let (c, none) = (room::GROUND, room::GROUND.fade(0.0));
        let at = p.map(|p| (p.0, p.1));
        e.l.quad(Tex::NONE, Blend::Alpha, at, [(0.0, 0.0); 4], [c, c, none, none], p.map(|p| p.2));
    }
    /// The water: what is seen of the room through it, as a round picture that always faces the eye
    fn water(&self, e: &mut Easel, at: &Mat, full: f32) {
        let on = e.eye.before(at);
        let far = -on.point([0.0; 3])[2];
        let (x, y, deep) = e.eye.spot(&on, [0.0; 3]);
        let half = e.eye.zoom() * GLASS / libm::sqrtf(far * far - GLASS * GLASS);
        let f = if e.lower { art::BEHIND_LOW } else { art::BEHIND };
        square(e, f, (x, y, deep), half, Rgba::WHITE.fade(full));
    }
}

impl Thing for Scene {
    type Rules = Globe;
    const NUMBER: u8 = super::GLOBE;
    const GROUP: u16 = crate::art::GLOBE;
    const CM: f32 = CM;
    const SPOT: (f32, f32) = SPOT;
    const FACE: f32 = 0.0;
    const MAT: f32 = STANDS;

    /// Upside down it is put on its foot first.
    fn stands(&self, r: &Globe) -> bool {
        let v = r.view();
        v.angle == 0.0 && v.give.abs() < 0.01
    }
    fn put_down(&mut self, r: &mut Globe) {
        r.upright();
    }
    const TIPS_ABOVE: bool = true;
    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr(
                "Y를 누르면 거꾸로 선다. 끌면 어느 쪽으로든 돈다",
                "Y stands it on its head. Drag it to turn it any way",
            ),
            w.tr(
                "열쇠를 돌리면 감기고, 나무 받침을 톡 하면 다른 곡",
                "Turn the key to wind it. Tap the wood for another tune",
            ),
            w.tr("서랍의 스티커가 눈사람 자리에 들어간다", "Stickers from the drawer can take the snowman's place"),
        ]
        .into()
    }
    const PAD: bool = true;
    fn solid(&self, r: &Globe) -> Option<Solid> {
        let ((s, c), up) = (sin_cos(held(r).0), held(r).1);
        let middle = (GLASS + STANDS) / 2.0;
        Some(Solid { middle: [middle * s, 0.0, up + middle * c], half: [FOOT, FOOT, (GLASS - STANDS) / 2.0] })
    }
    /// All but the key
    fn only_tapped(&self, _r: &Globe, (x, y): (f32, f32)) -> bool {
        !on_base([x, y]) || x.abs() >= 1.0
    }
    fn swung(&mut self, r: &mut Globe, by: &Motion) {
        self.turned = by.rotation[2][2].min(by.rotation[0][0]) < 0.999;
        r.back_axis(turn::back_in(by, TIP));
        r.swung(turn::down_in(by, TIP), turn::seen_from(by, TIP, by.w), by.jolt);
    }
    fn upper(&self, r: &Globe) -> Hold {
        // art/globe/make.py bends the mat for this place and the one below
        let stands = Hold { at: [0.0, 0.75, -29.5], turn: 0.42, tip: -1.10, side: 0.0, glass: 31.0, eyes: 1.1 };
        // and what stands on its underside can be read
        stands.to(&Hold { at: [0.0, 0.0, -31.5], turn: 0.2, tip: -0.68, ..stands }, over(r))
    }
    fn lower(&self, r: &Globe) -> Hold {
        let stands = Hold { at: [0.0, 2.76, -FAR], turn: 0.0, tip: TIP, side: 0.0, glass: 24.0, eyes: 0.0 };
        // upside down the foot is above, and the snow that lies in the glass is seen too
        stands.to(&Hold { at: [0.0, 0.7, -34.0], ..stands }, over(r))
    }
    fn place(&self, r: &Globe, (x, y): (f32, f32)) -> (f32, f32) {
        let [l, t, right, b] = FIND;
        if self.stickers.any() && !self.turned && over(r) < 0.1 && (t..b).contains(&y) {
            for (x, to, who) in [(x, STAND, self.stickers.next()), (320.0 - x, STOOD, self.stickers.before())] {
                if (l..right).contains(&x) && who.is_some() {
                    return (to[0], to[1]);
                }
            }
        }
        let (s, c) = sin_cos(TIP);
        let (a, up) = held(r);
        let at = self.lower(r).at;
        let cm = CM * (FAR - BEFORE) / (-at[2] - BEFORE);
        let (x, y) = ((x - 160.0) / cm, (120.0 - y) / cm - at[1]);
        let z = (y - c * FRONT) / -s - up;
        let (s, c) = sin_cos(a);
        (x * c - z * s, x * s + z * c)
    }
    fn has(&self, r: &Globe, (x, y): (f32, f32)) -> bool {
        if [x, y] == STAND || [x, y] == STOOD {
            return true;
        }
        // the glass stands further away than the front of the foot: there it seems smaller and higher up
        let (s, c) = sin_cos(held(r).0);
        let (u, v) = (x + 0.62 * s, y - 0.62 * c);
        // upside down its underside is seen above the front
        let end = STANDS - 0.1 - 1.3 * over(r);
        u * u + v * v < 2.76 * 2.76 || x.abs() < 2.95 && y > end && on_base([x, y])
    }
    fn feed(&mut self, r: &mut Globe, _m: &Moment) {
        r.figures(self.stickers.any());
        let song = r.view().song;
        if self.song != Some(song) {
            self.song = Some(song);
            let (notes, long, pace) = TUNES[song as usize % TUNES.len()];
            let mut all = [Pluck::default(); 256];
            for (to, &(at, tone)) in all.iter_mut().zip(notes) {
                *to = Pluck { at, tone };
            }
            let all = &all[..notes.len().min(256)];
            comb_file(all, all.len() as i32, &mut self.tone, &mut [0; 256]);
            r.cylinder(all, long, pace);
        }
    }
    fn step(&mut self, r: &Globe) -> bool {
        let was = self.down;
        self.down.step(0.0, 900.0, 26.0);
        for e in r.events() {
            match e.sound {
                Sound::Bottom => self.down.v = 0.8,
                Sound::Snap => self.down.v = 0.45,
                _ => {}
            }
        }
        let figure = r.view().figure;
        let to = if *self.figure.get_or_insert(figure) == figure { 0.0 } else { 1.0 };
        let off = self.off;
        self.off = (off + (to - off).clamp(-0.07, 0.07)).clamp(0.0, 1.0);
        was != self.down || off != self.off
    }
    fn orders(&mut self, r: &mut Globe, gone: bool, out: &mut Vec<Intent>) {
        if gone {
            return;
        }
        self.stickers.step(&r.note, out);
        let figure = Some(r.view().figure);
        if self.off == 1.0 && self.figure != figure {
            let by = r.view().figure.wrapping_sub(self.figure.unwrap_or_default()) as i8;
            r.note = self.stickers.swap(by as i32, out).into();
            self.figure = figure;
        }
    }
    fn uploads(&mut self, _r: &Globe, gone: bool, out: &mut Vec<Upload>) {
        self.stickers.uploads(gone, out);
    }
    fn lasts(&self, e: &Event) -> u64 {
        match e.sound {
            Sound::Wind | Sound::Snap => 45,
            Sound::Glass => 140,
            Sound::Bubble => 460,
            // a high tooth is still after half the time of a low one
            Sound::Pluck => self.tone.get(e.part as usize).map_or(600, |t| (460 - 10 * *t as i32) as u64),
            _ => 110,
        }
    }
    fn pitch(&self) -> f32 {
        self.high
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        self.high = 1.0;
        let (takes, loud, vary): (&[u16], f32, f32) = match e.sound {
            Sound::Glass => (&snd::TAP, 0.45, 0.04),
            Sound::Wind | Sound::Snap => (&snd::WIND, 0.4, 0.03),
            Sound::Bubble => (&snd::SLOSH, 0.45, 0.06),
            Sound::Bottom => (&snd::DOWN, 0.7, 0.04),
            Sound::Stop => (&snd::DOWN, 0.4, 0.04),
            Sound::Pluck => {
                let tone = self.tone.get(e.part as usize)?;
                let k = snd::TONES.iter().position(|t| t == tone)?;
                // teeth that share a tone are filed by hand, and no pin stands exactly like the next
                self.high = 1.0 + 0.0012 * ((e.part * 7 % 5) as f32 - 2.0);
                self.pins = self.pins.wrapping_mul(5).wrapping_add(3);
                (snd::COMB.get(k..k + 1)?, 0.48 + 0.01 * (self.pins >> 4) as f32, 0.0)
            }
            _ => return None,
        };
        Some(Voice { takes, loud, vary })
    }
    /// What leans at the foot stays there while the globe is in the hand.
    fn beside(&mut self, _r: &Globe, e: &mut Easel) {
        self.edge(e);
        self.waits(e, true);
        self.waits(e, false);
    }
    fn draw(&mut self, r: &Globe, e: &mut Easel) {
        let s = r.view();
        let (a, up) = held(r);
        let up = up + self.down.at.max(0.0) * 0.6 + 0.12 * e.stir;
        if e.mat {
            self.edge(e);
            self.waits(e, true);
            if s.angle != 0.0 {
                self.waits(e, false);
            }
        }
        let shaded = Mat::moved(SHADED[0], SHADED[1], 0.0);
        e.shadow(&art::SHADE, SHADES, &shaded, Self::MAT + 0.002 + up, up, 0.60 / (1.0 + 0.25 * up));
        let lies = lying(e);
        let at = Mat::turn_x(-FRAC_PI_2 * lies) * Mat::moved(0.0, 0.0, up) * Mat::turn_y(a);
        let glass = at * Mat::turn_z(s.yaw);
        let above = lies == 0.0 && e.eye.before(&at).direction([0.0, 0.0, 1.0])[2] > ABOVE;
        if above {
            e.look(LACQUER);
            e.mesh(art::FOOT, art::ATLAS, &at);
        }
        self.water(e, &at, 1.0 - 0.7 * lies);
        let flakes = self.flakes(r, e, &glass);
        self.snow(&flakes, e, true);
        e.look(RESIN);
        let town = glass * Mat::turn_z(s.platform);
        e.mesh(art::TOWN, art::ATLAS, &town);
        e.look(LAMP);
        e.mesh(art::LAMPS, art::ATLAS, &town);
        e.look(RESIN);
        self.figure(e, &town, lies);
        self.snow(&flakes, e, false);
        if !above {
            e.look(LACQUER);
            e.mesh(art::FOOT, art::ATLAS, &at);
        }
        if e.mat && s.angle == 0.0 {
            self.waits(e, false);
        }
        e.look(SHINY);
        // clockwise for the hand in front of it
        e.mesh(art::KEY, art::ATLAS, &(at * Mat::moved(0.0, 0.0, KEY) * Mat::turn_y(s.key + s.give)));
        self.air(r, e, &glass);
        // only what it mirrors is seen of the glass
        e.look(CLEAR);
        e.glass(art::GLASS, art::CLEAR, &at);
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
        model::Playing,
        work::{Bench, Go},
        Input, Intent, Keys,
    };
    use alloc::vec::Vec;
    use ft_base::{files::Mem, time::Date};
    use ft_drawer::{page::Page, stamps};
    use ft_toys::Action;

    struct Desk {
        toy: Stage<Scene>,
        demo: Demo,
        now: u64,
        /// Sounds that the rules have made, and that were given to the player
        made: usize,
        heard: Vec<u16>,
        card: Mem,
    }
    impl Desk {
        fn new(state: Playing) -> Desk {
            let mut demo = Demo::new();
            demo.state = state;
            Desk { toy: Stage::new(), demo, now: 1000, made: 0, heard: Vec::new(), card: Mem::new() }
        }
        fn go(&mut self, i: Input, frames: usize) {
            for _ in 0..frames {
                self.now += if self.now % 3 == 0 { 16 } else { 17 };
                let m = Moment { model: &self.demo, dt: 1.0 / 60.0, time: 0.0, tilt: i.tilt, depth: 0.0 };
                let mut out = Vec::new();
                self.toy.uploads(&mut Vec::new());
                self.toy.step(&m, &Input { now: self.now, dt: 17, ..i }, &mut out);
                self.made += self.toy.rules().events().iter().filter(|e| e.action == Action::None).count();
                for o in &out {
                    let Intent::Work(w) = o else { continue };
                    while w.step(&Bench::new(&self.card, (true, true), Date::default(), 0, false)) != Go::Over {}
                }
                self.heard
                    .extend(out.iter().filter_map(|o| if let Intent::Sound(id, ..) = o { Some(*id) } else { None }));
            }
        }
        fn count(&mut self) -> (usize, usize) {
            let n = (core::mem::take(&mut self.made), self.heard.len());
            self.heard.clear();
            n
        }
    }

    #[test]
    fn whatever_makes_a_sound_is_heard() {
        let mut d = Desk::new(Playing::Paused);
        d.go(Input::default(), 20);
        // the key goes round by hand, twice in two seconds
        for i in 0..120 {
            let (s, c) = sin_cos(i as f32 * PI / 30.0);
            d.go(Input { touch: Some((160.0 + 26.0 * c, 168.0 + 26.0 * s)), ..Input::default() }, 1);
        }
        d.go(Input::default(), 4);
        let n = d.count();
        assert!(n.0 > 20 && n.0 == n.1, "{n:?}");
        // each tune once, and no note of it is left out
        for _ in 0..TUNES.len() {
            d.go(Input { keys: Keys::A, ..Input::default() }, 2);
            d.go(Input::default(), 200);
            d.count();
            d.go(Input::default(), 60 * 40);
            let n = d.count();
            assert!(n.0 > 80 && n.0 == n.1, "{n:?}");
            d.go(Input { keys: Keys::X, ..Input::default() }, 2);
        }
        // eleven quick taps on the glass
        d = Desk::new(Playing::Paused);
        d.go(Input::default(), 20);
        for _ in 0..11 {
            d.go(Input { touch: Some((160.0, 60.0)), ..Input::default() }, 2);
            d.go(Input::default(), 5);
        }
        assert_eq!(d.count(), (11, 11));
    }
    #[test]
    fn no_snow_shines_through_the_house() {
        let ground = |x: f32, y: f32| LENS * (-1.65 - 0.075 * (x * x + y * y));
        for tip in [TIP, -1.10] {
            let (up, back) = sin_cos(tip);
            for k in 0..48 {
                let (s, c) = sin_cos(k as f32 * PI / 24.0);
                let to = [up * s, up * c, back];
                for i in 0..99 {
                    // on its floor, which is turned by 18 degrees
                    let (u, v) = ((i % 11 - 5) as f32 * 0.19, (i / 11 - 4) as f32 * 0.17);
                    let (x, y) = (-0.50 + 0.951 * u - 0.309 * v, 0.36 + 0.309 * u + 0.951 * v);
                    assert!(Town::new(to).hides([x, y, ground(x, y)]), "{tip} {k}: {x} {y}");
                }
                // and what lies at the glass before the hand is always seen
                let (x, y) = (-1.95 * s, -1.95 * c);
                assert!(!Town::new(to).hides([x, y, ground(x, y)]), "{tip} {k}");
            }
        }
    }
    #[test]
    fn left_upside_down_it_stands_again_before_it_goes_back() {
        // buttons, a finger that still holds it, one that pushes the foot, the key half way round
        let hand = |keys, touch| Input { keys, touch, ..Input::default() };
        for (key, from, to) in [
            (Keys::Y, None, None),
            (Keys(0), Some((160.0, 90.0)), Some((160.0, 20.0))),
            (Keys(0), Some((90.0, 180.0)), Some((130.0, 180.0))),
            (Keys::A, None, None),
        ] {
            let mut d = Desk::new(Playing::Yes);
            d.go(Input::default(), 20);
            d.go(hand(key, from), 2);
            d.go(hand(key, to), 60);
            let mut frames = 0;
            while !d.toy.back() {
                d.go(hand(key | Keys::B, to), 1);
                frames += 1;
                assert!(frames < 60);
            }
            let s = d.toy.rules().view();
            assert_eq!(s.angle, 0.0);
            assert!(s.give.abs() < 0.01, "{}", s.give);
        }
    }
    #[test]
    fn the_stickers_are_beside_it_only_while_it_stands_there() {
        let mut d = Desk::new(Playing::Paused);
        let page = Page { w: 8, h: 6, flat: alloc::vec![0x801F; 48], ..Page::default() };
        stamps::save(&d.card, None, &page).unwrap();
        d.go(Input::default(), 20);
        let touch = |x, y| Input { touch: Some((x, y)), ..Input::default() };
        // the wood to the left of its key, or what leans there
        let tap = |d: &mut Desk| {
            d.go(touch(84.0, 160.0), 3);
            d.go(Input::default(), 60);
            (d.toy.rules().view().figure, d.toy.rules().view().song)
        };
        assert_eq!(tap(&mut d), (1, 0));
        // turned a little to the side by the mat
        (0..=20).for_each(|i| d.go(touch(300.0 - i as f32, 20.0), 1));
        d.go(Input::default(), 90);
        assert!(d.toy.is_turned());
        assert_eq!(tap(&mut d), (1, 1));
    }
    #[test]
    fn on_its_head_all_of_it_is_seen() {
        let mut d = Desk::new(Playing::Paused);
        d.go(Input::default(), 20);
        d.go(Input { keys: Keys::Y, ..Input::default() }, 2);
        d.go(Input::default(), 90);
        let r = d.toy.rules();
        let eye = room::lower(&d.toy.thing.lower(r));
        let (a, up) = held(r);
        let on = eye.before(&(Mat::moved(0.0, 0.0, up) * Mat::turn_y(a)));
        for k in 0..16 {
            let (s, c) = sin_cos(k as f32 * PI / 8.0);
            // its foot, and the glass as this eye sees it
            for p in [[FOOT * c, FOOT * s, STANDS], [GLASS * c, 0.0, GLASS * s]] {
                let (x, y, _) = eye.spot(&on, p);
                assert!((0.0..320.0).contains(&x) && (0.0..206.0).contains(&y), "{p:?}: {x} {y}");
            }
        }
    }
    #[test]
    fn a_finger_finds_every_part_of_it() {
        let mut d = Desk::new(Playing::Paused);
        let ask = |d: &Desk, p: (f32, f32)| {
            let at = d.toy.thing.place(d.toy.rules(), p);
            d.toy.thing.has(d.toy.rules(), at).then(|| on_base([at.0, at.1]))
        };
        d.go(Input::default(), 20);
        // left edge of the glass, its middle; the shoulder of the foot, its lower edge; the mat on both sides
        assert_eq!([(74.0, 40.0), (160.0, 60.0)].map(|p| ask(&d, p)), [Some(false); 2]);
        assert_eq!([(84.0, 112.0), (236.0, 112.0), (160.0, 196.0)].map(|p| ask(&d, p)), [Some(true); 3]);
        assert_eq!([(56.0, 40.0), (262.0, 60.0), (160.0, 216.0)].map(|p| ask(&d, p)), [None; 3]);
        // turned over: the label on its underside, the glass below, nothing above
        d.go(Input { keys: Keys::Y, ..Input::default() }, 60);
        assert_eq!([(160.0, 70.0), (100.0, 64.0)].map(|p| ask(&d, p)), [Some(true); 2]);
        assert_eq!(ask(&d, (160.0, 180.0)), Some(false));
        assert_eq!(ask(&d, (56.0, 30.0)), None);
    }
}
