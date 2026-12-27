// SPDX-License-Identifier: MIT
//! The bunch of keys: a tester for key switches with a small key on its ring. Rules and movement: `crates/toys/src/keys.rs`. Shapes and
//! colours: art/keys.
use super::{
    bar,
    room::{self, smooth, Hold, Ink, METAL, PAINT, PANE, PLASTIC},
    stage::{Easel, Stage, Thing, Voice},
    turn::{Solid, Turned},
    Toy, Want,
};
use crate::{
    art::{keys as art, keys_snd as snd},
    model::Playing,
    scene::Moment,
    words::Words,
    Intent,
};
use alloc::{boxed::Box, vec::Vec};
use core::f32::consts::{FRAC_PI_2, PI};
use ft_draw::{Blend, Font, Look as Stuff, Mat, Rgba, Sprite, Tex};
use ft_toys::{
    body::Motion,
    keys::{self, Hand, KeyRing, Keys, KINDS, LUG, PITCH, PLAYER, SLIDE, STEP},
    Action, Event, Sound,
};

/// Measures in cm, as in art/keys/make.py
const RIM: f32 = 0.26;
const FOOT: f32 = 0.62;
const TOP: f32 = FOOT + 0.86;
#[cfg(test)]
const ROUND: f32 = 1.;
const RING_HALF: (f32, f32) = (1.46, 1.46);
const KEY_HALF: (f32, f32) = (4.44, 1.26);
const HALF: (f32, f32) = (5.95, 3.67);
/// Where the case hides its own shadow
const HIDES: (f32, f32) = (4.0, 1.35);
const WARM: [f32; 3] = [1.0, 0.80, 0.50];

/// Signs with the lamp behind them: amber on the pale cap, where white would not be seen
const SHINE: [Rgba; 4] = [Rgba::hex(0xF07A10), Rgba::hex(0xFFF6D8), Rgba::hex(0xFFFBE0), Rgba::hex(0xFFD84A)];

const SIGNS: [Tex; 4] = [art::SIGN_Y, art::SIGN_X, art::SIGN_B, art::SIGN_A];
/// They shine by themselves.
const SIGN: Stuff = Stuff { around: [1.0; 3], key_rgb: [0.0; 3], fill_rgb: [0.0; 3], shine: 0.0, mirror: 0.0, ..PANE };

/// The underside, and how deep in it the floor of each switch lies
const UNDER: f32 = 0.92;
const PIT: f32 = 0.30;
/// Of each kind: its name on the case, and the colour of its stem
const NAMES: [(&str, u32); KINDS] =
    [("LINEAR", 0xC4322E), ("TACTILE", 0x8A5A3C), ("CLICKY", 0x3A6CC4), ("CLICKBAR", 0xEEECE2)];
/// The inside of each cap
const CUPS: [u32; 4] = [0xA8A292, 0x8E3A2E, 0x9E7A2C, 0x396675];
const INK: Rgba = Rgba::hex(0x463E38);
/// The paper on which a slow press is drawn: its lower left corner on the mat and its size, and on it the corner of the drawing with
/// the points of the paper for one mm and for one gf
const PAPER: ([f32; 2], [f32; 2]) = ([-4.75, 2.24], [3.25, 2.24]);
const DOT: f32 = 30.0;
const ZERO: (f32, f32) = (20.0, 13.0);
const MM: f32 = 17.5;
const GF: f32 = 0.57;

/// What only the eye sees
#[derive(Default)]
pub struct Look {
    /// The song if there is one, and whether it has a star and plays: that is what the signs on the caps tell
    song: Song,
    seen: Song,
    /// How far the paper has come from the left
    paper: f32,
    hint: u8,
}

type Song = (Option<u32>, bool, bool);

fn tint(c: [f32; 3]) -> Rgba {
    let [r, g, b] = c.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
    Rgba([r, g, b, 255])
}

/// Does the eye look at the names from over the caps, so far that these stand before them? From the upper edge of the letters to that of
/// a cap it is 0.5 cm away and 1.2 up.
fn over_names(eye: &room::Eye, at: &Mat) -> bool {
    eye.faces(at, RIM) && eye.faces(&(*at * Mat::moved(0.0, -1.20, RIM) * Mat::turn_x(-FRAC_PI_2 - 0.38)), 0.0)
}
impl Look {
    /// The names below the caps: which switch is in there now
    fn names(s: &KeyRing, e: &mut Easel, at: &Mat) {
        for (k, kind) in s.kinds.iter().enumerate() {
            let (name, color) = NAMES[*kind as usize & 3];
            let mut ink = Ink { font: Font::Small, color: INK, size: 1.0, cm: 33.0, face: RIM + 0.004, seed: 0.0 };
            // dot and name together stand in the middle of their cap
            let wide = e.t.width(Font::Small, name) as f32;
            let x = (k as f32 - 1.5) * PITCH * 33.0 - (wide + 8.0) / 2.0;
            e.write(&ink, at, name, x + 8.0, -55.0);
            ink.color = Rgba::hex(color);
            if e.eye.faces(at, RIM) {
                let on = e.eye.before(at);
                for (r, c) in [(2.9, INK), (2.1, ink.color)] {
                    let p = |x0: f32, y0: f32| [(x + 2.0 + r * x0) / 33.0, (-43.0 + r * y0) / 33.0, RIM + 0.005];
                    // eight corners are round enough for six points
                    room::sheet(e.l, &e.eye, &on, &WHOLE, (0.0, 1.0), (3, 1), Blend::Alpha, c, &|u, v| {
                        let half = if (0.2..0.8).contains(&u) { 1.0 } else { 0.45 };
                        p(2.0 * u - 1.0, (1.0 - 2.0 * v) * half)
                    });
                }
            }
        }
    }
    /// A strip of the paper that a slow press draws on: force over way, down with ink and back with a paler one
    fn curves(&self, s: &KeyRing, e: &mut Easel) {
        let there = if e.mat { 1.0 } else { e.ground.as_ref().map_or(0.0, |g| g.there) };
        let come = smooth(self.paper) * smooth(there * 2.0 - 1.0);
        if come <= 0.0 {
            return;
        }
        let ([x0, y0], [w, h]) = PAPER;
        let level = Self::MAT + 0.012;
        let at = Mat::moved(x0 - 7.0 * (1.0 - come), y0, level) * Mat::turn_z(0.05);
        let on = e.eye.before(&at);
        let mut flat = |c: Rgba, p: [(f32, f32); 4]| {
            let q = p.map(|(x, y)| e.eye.spot(&on, [x / DOT, y / DOT, 0.0]));
            e.l.quad(Tex::NONE, Blend::Alpha, q.map(|q| (q.0, q.1)), [(0.0, 0.0); 4], [c; 4], q.map(|q| q.2));
        };
        let (w, h) = (w * DOT, h * DOT);
        let area = |x: f32, y: f32, w: f32, h: f32| [(x, y + h), (x + w, y + h), (x, y), (x + w, y)];
        for k in 0..3 {
            let k = k as f32;
            flat(Rgba([6, 22, 24, 40]), area(1.0 - k, -2.5 - k, w + 2.0 * k, h + k));
        }
        flat(bar::CREAM, area(0.0, 0.0, w, h));
        let (zx, zy) = ZERO;
        let grid = Rgba::hex(0xB9A98C);
        for mm in 1..=4 {
            flat(grid.fade(0.6), area(zx + mm as f32 * MM, zy, 0.8, 80.0 * GF));
        }
        for gf in [20.0, 40.0, 60.0, 80.0] {
            flat(grid.fade(0.6), area(zx, zy + gf * GF, 4.0 * MM, 0.8));
        }
        flat(INK, area(zx, zy, 4.0 * MM + 4.0, 1.2));
        flat(INK, area(zx, zy, 1.2, 80.0 * GF + 5.0));
        for (kind, [down, up]) in s.traced.iter().enumerate() {
            let c = Rgba::hex([0xC4322E, 0x8A5A3C, 0x3A6CC4, 0x5E6066][kind]);
            for (from, to, way, c, thick) in [(*up, *down, false, c.fade(0.45), 0.9), (0.0, *down, true, c, 1.3)] {
                for w in keys::force(kind, way).windows(2) {
                    let ([x0, f0], [x1, f1]) = (w[0], w[1]);
                    let rise = (f1 - f0) / (x1 - x0);
                    // the drawing ends at 80 gf: at the floor it goes up without end
                    let end = if f1 > 80.0 { x0 + (80.0 - f0) / rise } else { x1 };
                    let (a, b) = (x0.clamp(from, to), end.clamp(from, to));
                    if b - a < 0.002 {
                        continue;
                    }
                    let place = |x: f32| (zx + x * MM, zy + (f0 + (x - x0) * rise) * GF);
                    let ((ax, ay), (bx, by)) = (place(a), place(b));
                    let long = libm::hypotf(bx - ax, by - ay).max(0.01);
                    let (nx, ny) = (-(by - ay) / long * thick, (bx - ax) / long * thick);
                    flat(c, [(ax + nx, ay + ny), (bx + nx, by + ny), (ax - nx, ay - ny), (bx - nx, by - ny)]);
                }
            }
        }
        let ink = Ink { font: Font::Small, color: INK, size: 1.0, cm: DOT, face: 0.0, seed: 0.0 };
        // the feet of these letters stand eight points higher than those of a hand
        for (s, x, y) in [
            ("80", 4.0, zy + 80.0 * GF - 12.0),
            ("gf", zx + 4.0, zy + 80.0 * GF - 12.0),
            ("40", 4.0, zy + 40.0 * GF - 12.0),
            ("0", 9.0, 0.0),
            ("4 mm", zx + 3.0 * MM - 4.0, 0.0),
        ] {
            e.write(&ink, &at, s, x, y - 5.0);
        }
    }
}
/// The empty picture: a plain colour
const WHOLE: Sprite = Sprite { tex: Tex::NONE, x: 0, y: 0, w: 8, h: 8, scale: 1 };

impl Thing for Look {
    type Rules = Keys;
    const NUMBER: u8 = super::KEYS;
    const GROUP: u16 = crate::art::KEYS;
    const CM: f32 = 34.0;
    const SPOT: (f32, f32) = (160.0, 151.0);
    const FACE: f32 = TOP;
    const MAT: f32 = -1.02;
    const LONG: u64 = 200;

    fn upper(&self, _r: &Keys) -> Hold {
        Hold { at: [0.1, -1.0, -21.8], turn: 0.18, tip: -0.50, side: 0.0, glass: 21.3, eyes: 1.3 }
    }
    fn middle(&self, _r: &Keys) -> [f32; 3] {
        [0.0, 0.8, 0.0]
    }
    /// The caps stand high above the case, and that above the ring on the mat: each is seen as large as it is far away. What a finger
    /// has keeps its height, or it jumps under a finger that goes on to the next.
    fn place(&self, r: &Keys, (x, y): (f32, f32)) -> (f32, f32) {
        let far = room::ZOOM[1] / Self::CM;
        let on = |level: f32| {
            let k = (far + Self::FACE - level) / far / Self::CM;
            ((x - 160.0) * k + (160.0 - Self::SPOT.0) / Self::CM, (120.0 - y) * k + (Self::SPOT.1 - 120.0) / Self::CM)
        };
        let (cap, case) = (on(TOP), on(RIM));
        match r.held() {
            Some(Hand::Key(_)) => cap,
            Some(Hand::Slide | Hand::Player | Hand::Name(_)) => case,
            None if case.1 < -1.02 => case,
            None if cap.1 < 0.85 => cap,
            None if case.1 < LUG[1] => case,
            _ => on(-0.9),
        }
    }
    fn miss(&mut self, _: &Keys, (x, _): (f32, f32)) {
        self.hint = ((x / PITCH + 2.0) as u8).min(3);
    }
    fn has(&self, r: &Keys, (x, y): (f32, f32)) -> bool {
        r.has(x, y)
    }
    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr("이름을 톡 하면 다른 스위치가 꽂힌다", "Tap a name: another kind of switch goes in"),
            w.tr("원형 패드로 천천히 누르면 힘이 그려진다", "Press slowly with the circle pad: its force is drawn"),
            w.tr("바닥을 끌면 돌고, 바닥을 톡 하면 제자리", "Drag the mat to turn it. Tap the mat to put it straight"),
        ]
        .into()
    }
    fn solid(&self, r: &Keys) -> Option<Solid> {
        (r.held().is_none()).then_some(Solid { middle: [0.0, 0.225, 0.24], half: [4.35, 1.85, 1.24] })
    }
    fn hanging(&self, r: &Keys, there: f32, t: &mut Turned) {
        let h = r.view().hanging(there);
        let (s, c) = ft_draw::mat::sin_cos(h.pitch);
        let (a, b) = ft_draw::mat::sin_cos(h.yaw);
        let centre = [LUG[0] - a * c, LUG[1] + b * c, -0.45 + s];
        t.loop_at = Some((centre, 1.56));
        t.end = core::array::from_fn(|i| h.tip[i] + 0.085 * (h.tip[i] - h.bow[i]));
        let low = (t.at.point(h.tip)[2] - 0.25).min(t.at.point(h.bow)[2] - 0.68);
        t.high = t.high.max((Self::MAT - low) * t.away);
    }
    fn swung(&mut self, r: &mut Keys, by: &Motion) {
        r.swung(by);
    }
    fn feed(&mut self, r: &mut Keys, m: &Moment) {
        r.wrist(m.tilt);
        let now = m.model.now();
        self.song = ((now.state != Playing::Nothing).then_some(now.id), now.starred, now.state == Playing::Yes);
    }
    fn step(&mut self, r: &Keys) -> bool {
        let paper = self.paper;
        if r.view().slow {
            self.paper = (paper + 1.0 / 28.0).min(1.0);
        }
        core::mem::replace(&mut self.seen, self.song) != self.song || paper != self.paper
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        let (takes, loud): (&'static [u16], f32) = match (e.sound, e.part) {
            // under a quick finger the first touch is not heard
            (Sound::Tap, _) if e.hard < 0.6 => (&snd::TOUCH, 0.5),
            (Sound::Snap, 2) => (&snd::SNAP, 0.55),
            (Sound::Snap, 3) => (&snd::BAR, 0.55),
            (Sound::Return, 2) => (&snd::BACK, 0.5),
            (Sound::Return, 3) => (&snd::BAR_BACK, 0.6),
            (Sound::Bottom, 0) => (&snd::LINEAR_DOWN, 0.55),
            (Sound::Bottom, 1) => (&snd::TACTILE_DOWN, 0.55),
            (Sound::Bottom, _) => (&snd::CLICKY_DOWN, 0.45),
            (Sound::Release, 0) => (&snd::LINEAR_UP, 0.45),
            (Sound::Release, 1) => (&snd::TACTILE_UP, 0.45),
            (Sound::Release, _) => (&snd::CLICKY_UP, 0.4),
            (Sound::Open, _) => (&snd::PULL, 0.5),
            (Sound::Shut, _) => (&snd::SEAT, 0.55),
            (Sound::Lever, _) => (&snd::SLIDE, 0.5),
            (Sound::Stop, _) => (&snd::STOP, 0.5),
            (Sound::Ring, _) => (&snd::RING, 0.22),
            (Sound::Knock, _) => (&snd::KNOCK, 0.45),
            _ => return None,
        };
        Some(Voice { takes, loud, vary: 0.03 })
    }
    fn lasts(&self, e: &Event) -> u64 {
        match e.sound {
            // so short that it takes no place from the stop right after it
            Sound::Tap | Sound::Snap | Sound::Return | Sound::Lever | Sound::Stop => 0,
            Sound::Bottom => 45,
            Sound::Release => 30,
            _ => 120,
        }
    }
    fn act(&mut self, a: &Action, out: &mut Vec<Intent>) -> Option<Want> {
        if let (Action::Star, (Some(id), starred, _)) = (a, self.song) {
            out.push(Intent::Star(id, !starred));
        }
        None
    }
    fn takes_b(&self, _r: &Keys) -> bool {
        true
    }
    fn put_down(&mut self, r: &mut Keys) {
        r.put_down();
    }
    fn beside(&mut self, r: &Keys, e: &mut Easel) {
        self.curves(r.view(), e);
    }
    fn draw(&mut self, r: &Keys, e: &mut Easel) {
        let s = r.view();
        // in the hand it is its picture again: lamp off, everything in the middle
        let there = if e.mat { 1.0 } else { e.ground.as_ref().map_or(0.0, |g| g.there) };
        let glow = s.glow * there;
        let at = Mat::ONE;
        let h = s.hanging(there);
        let pivot = at * Mat::moved(LUG[0], LUG[1], -0.45) * Mat::turn_z(h.yaw);
        let hoop = pivot * Mat::turn_x(h.pitch);
        // The asset has the slope of the wire on the mat baked into it.
        let turn = pivot * Mat::turn_x(h.pitch + 0.22848) * Mat::moved(0., 0., 0.45);
        let hangs = at
            * Mat::moved(h.bow[0], h.bow[1], h.bow[2])
            * Mat::turn_z(h.yaw)
            * Mat::turn_x(h.pitch)
            * Mat::turn_z(-h.slide)
            * Mat::turn_y(h.bend)
            * Mat::turn_x(h.roll);

        if e.mat {
            self.curves(s, e);
        }
        let floor = Self::MAT + 0.002;
        let ring = hoop * Mat::moved(0., 1., 0.);
        let shadow = |e: &mut Easel, sprite: &Sprite, size, m: Mat| {
            let z = m.0[2][3];
            if let Some(g) = e.ground.as_mut().filter(|g| g.turned.is_some()) {
                if let Some(mut turned) = g.turned {
                    // At grazing angles the wire is much thinner than the case.
                    turned.solid.half[2] = 0.09;
                    turned.shadow(g.l, &g.eye, sprite, size, &m, 0., z - floor, 0.66 * g.there * g.there, None);
                }
            } else {
                let mut flat = m;
                flat.0[2] = [0., 0., 0., 0.];
                e.shadow(sprite, size, &flat, floor, 0., 0.68);
            }
        };
        shadow(e, &art::KEY_SHADE, KEY_HALF, hangs);
        shadow(e, &art::RING_SHADE, RING_HALF, ring);
        e.shadow_beside(&art::SHADE, HALF, HIDES, &at, floor, 0.62);

        // writing knows no depth: where a cap hides a name, the case comes before the caps
        let case = |e: &mut Easel| {
            e.look(Stuff { around: PAINT.around, ..PLASTIC });
            e.mesh(art::CASE, art::ATLAS, &at);
            Self::names(s, e, &at);
        };
        let out = (0..4).any(|k| s.pulled(k) * there > 0.0);
        let covered = out && e.eye.faces(&at, RIM) || over_names(&e.eye, &at);
        if covered {
            case(e);
        }
        // what stands in front comes first, so that little is painted twice
        let place = |k: usize| at * Mat::moved((k as f32 - 1.5) * PITCH, 0.0, 0.0);
        let light = |k: usize| (glow * 1.3 + s.flash[k] * 0.6 * there).min(1.0);
        let mut signs = [at; 4];
        // from so far below that the case hides what is between it and the caps, and shows its pits
        let below = at * Mat::turn_y(PI);
        let steep = e.eye.faces(&below, UNDER + 1.5);
        for (k, cap) in [art::CAP_Y, art::CAP_X, art::CAP_B, art::CAP_A].into_iter().enumerate() {
            let sw = &s.switches[k];
            // off its middle a cap leans on its stem, most at the top of its way
            let loose = (sw.x / 0.5).min(1.0) * (3.2 - sw.x * 0.35);
            let [x, y] = s.lean[k].map(|l| (l * loose).to_radians());
            // changed for another, it goes up out of its place, over, and down again
            let out = s.pulled(k) * there;
            let up = 2.6 * (1.0 - (2.0 * smooth(out) - 1.0) * (2.0 * smooth(out) - 1.0));
            let press = if k == self.hint as usize { sw.x.max(1.4 * e.stir) } else { sw.x };
            signs[k] = place(k)
                * Mat::moved(0.0, 0.0, FOOT - press * 0.1 + up)
                * Mat::turn_y(x)
                * Mat::turn_x(-y - 2.0 * PI * smooth(out));
            let v = 0.04 + light(k) * 0.20;
            let a = PLASTIC.around;
            e.look(Stuff { around: [0, 1, 2].map(|i| a[i] + v * WARM[i]), ..PLASTIC });
            // further down there is less light between its neighbours: from straight above nothing else is seen of a press
            let deep = 1.0 - press * if e.lower { 0.036 } else { 0.018 };
            e.l.mesh(cap, 0, art::ATLAS, &signs[k], tint([deep; 3]));
            let stem = Rgba::hex(NAMES[s.kinds[k] as usize & 3].1);
            if out > 0.0 {
                if !e.eye.faces(&signs[k], 0.0) {
                    e.l.mesh(art::CUP, 0, art::ATLAS, &signs[k], Rgba::hex(CUPS[k]));
                }
                e.l.mesh(art::STEM, 0, art::ATLAS, &signs[k], stem);
            } else if !e.eye.faces(&at, FOOT) {
                e.l.mesh(art::LID, 0, art::ATLAS, &signs[k], Rgba::hex(CUPS[k]));
                if !steep {
                    e.l.mesh(art::STEM, 0, art::ATLAS, &signs[k], stem);
                }
            }
        }
        // the housings are milky: the lamp in them shines through
        // from further below the case hides them too
        let some = if e.eye.faces(&below, UNDER + 8.0) { 0 } else { 4 };
        for k in 0..some {
            let v = light(k);
            e.look(Stuff { around: WARM.map(|c| 0.42 + v * c * 0.6), ..PLASTIC });
            e.l.mesh(art::SWITCH, 0, art::ATLAS, &place(k), tint([0.55 + 0.9 * v, 0.57 + 0.6 * v, 0.60 + 0.15 * v]));
        }
        e.look(PLASTIC);
        for k in 0..some {
            let v = light(k);
            e.l.mesh(art::PLATE, 0, art::ATLAS, &place(k), tint([0.16 + 1.2 * v, 0.20 + 1.1 * v, 0.34 + 0.9 * v]));
        }
        if !covered {
            case(e);
        }
        e.look(Stuff { around: PAINT.around, ..PLASTIC });
        let knob = (s.knob - 1.0) * there * STEP;
        e.mesh(art::KNOB, art::ATLAS, &(at * Mat::moved(SLIDE[0] + knob, SLIDE[1], 0.0)));
        let knob = (s.other * there - 0.5) * STEP;
        e.mesh(art::KNOB, art::ATLAS, &(at * Mat::moved(PLAYER[0] + knob, PLAYER[1], 0.0)));
        if steep {
            for k in 0..4 {
                e.mesh(art::PINS, art::ATLAS, &(below * Mat::moved((k as f32 - 1.5) * PITCH, 0.0, UNDER - PIT)));
            }
        }

        e.look(METAL);
        e.mesh(art::RING, art::ATLAS, &turn);
        e.look(Stuff { shine: 0.29, mirror: 0.38, ..METAL });
        e.mesh(art::KEY, art::ATLAS, &hangs);

        // As keys of a player their signs shine, if there is a song: the first while it plays, the last when it has its star
        let on = s.other * s.knob.min(1.0) * there;
        if on > 0.0 {
            e.look(SIGN);
            let any = self.song.0.is_some();
            let full = [self.song.2, any, any, any && self.song.1];
            for (k, m) in signs.iter().enumerate() {
                let v = on * (if full[k] { 0.85 } else { 0.0 } + s.flash[k] * 0.4).min(1.0);
                if v > 0.0 && e.eye.faces(m, 0.85) {
                    e.l.mesh(SIGNS[k], 1, art::SIGNS, m, SHINE[k].fade(v));
                }
            }
        }
    }
}

pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::<Look>::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, Input, Keys as Buttons, Model};
    use ft_draw::Type;

    /// The thing on the table of the demo, and somebody who touches it
    struct Desk {
        toy: Stage<Look>,
        demo: Demo,
        now: u64,
        out: Vec<Intent>,
    }
    impl Desk {
        fn new() -> Desk {
            let mut d = Desk { toy: Stage::new(), demo: Demo::new(), now: 1000, out: Vec::new() };
            d.go(Input::default(), 60);
            d
        }
        fn go(&mut self, i: Input, pictures: usize) {
            for _ in 0..pictures {
                self.now += 17;
                let m = Moment { model: &self.demo, dt: 1.0 / 60.0, time: 0.0, tilt: i.tilt, depth: 0.0 };
                self.toy.step(&m, &Input { now: self.now, dt: 17, ..i }, &mut self.out);
            }
        }
        fn press(&mut self, keys: Buttons, down: usize, up: usize) {
            self.go(Input { keys, ..Input::default() }, down);
            self.go(Input::default(), up);
        }
        fn heard(&self, takes: &[u16]) -> usize {
            self.out.iter().filter(|o| matches!(o, Intent::Sound(id, ..) if takes.contains(id))).count()
        }
        fn asked(&mut self, i: Intent) -> usize {
            self.out.drain(..).filter(|o| *o == i).count()
        }
    }
    #[test]
    fn three_seconds_with_the_whole_bunch() {
        for pen in [false, true] {
            let mut d = Desk::new();
            let mut range = [(f32::MAX, f32::MIN); 3];
            for k in 0..180 {
                let wave = (k as f32 * core::f32::consts::PI / 10.).cos();
                let touch = pen.then_some((160. - 130. * wave, 12.));
                let tilt = if pen { (0., 0.) } else { (0.22 * wave, 0.) };
                d.go(Input { touch, tilt, ..Input::default() }, 1);
                let s = d.toy.rules().view();
                let v = s.hanging(1.).tip;
                for (r, x) in range.iter_mut().zip(v) {
                    *r = (r.0.min(x), r.1.max(x));
                }
            }
            let travel = range.map(|(lo, hi)| hi - lo);
            let rings = d.heard(&snd::RING);
            let moves = if pen { travel[2] > 2. } else { travel[1] > 0.6 };
            assert!(moves && (2..=14).contains(&rings), "{travel:?} {rings}");
        }
    }
    #[test]
    fn a_miss_dips_only_the_nearest_cap_without_pressing_it() {
        let heights = |d: &mut Desk| {
            let m = Moment { model: &d.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            let mut l = ft_draw::List::default();
            d.toy.bottom(&m, &mut l, &mut Type::new());
            [art::CAP_Y, art::CAP_X, art::CAP_B, art::CAP_A].map(|cap| {
                l.cmds
                    .iter()
                    .find_map(|cmd| match *cmd {
                        ft_draw::Cmd::Mesh { mesh, at, .. } if mesh == cap => Some(l.mats[at as usize].0[2][3]),
                        _ => None,
                    })
                    .unwrap()
            })
        };
        for (key, x) in [5., 120., 190., 315.].into_iter().enumerate() {
            let mut d = Desk::new();
            let rest = heights(&mut d);
            d.out.clear();
            d.go(Input { touch: Some((x, 6.)), ..Input::default() }, 2);
            d.go(Input::default(), 4);
            let down = heights(&mut d);
            for i in 0..4 {
                assert_eq!(down[i] < rest[i], i == key);
            }
            d.go(Input::default(), 30);
            assert_eq!(heights(&mut d), rest);
            assert!(d.out.is_empty(), "{:?}", d.out);
        }
    }
    #[test]
    fn no_quick_press_is_swallowed() {
        for (key, takes) in [
            (Buttons::Y, &[&snd::LINEAR_DOWN[..], &snd::LINEAR_UP][..]),
            (Buttons::X, &[&snd::TACTILE_DOWN, &snd::TACTILE_UP]),
            (Buttons::B, &[&snd::SNAP, &snd::BACK, &snd::CLICKY_DOWN, &snd::CLICKY_UP]),
            (Buttons::A, &[&snd::BAR, &snd::BAR_BACK, &snd::CLICKY_DOWN, &snd::CLICKY_UP]),
        ] {
            let mut d = Desk::new();
            for _ in 0..40 {
                d.press(key, 2, 5);
            }
            for t in takes {
                assert_eq!(d.heard(t), 40);
            }
            assert!(!d.toy.back(), "a short B is a key here");
        }
        let mut d = Desk::new();
        for _ in 0..20 {
            d.press(Buttons::Y | Buttons::X, 3, 9);
        }
        assert_eq!((d.heard(&snd::LINEAR_DOWN), d.heard(&snd::TACTILE_DOWN)), (20, 20));
    }
    #[test]
    fn a_finger_reaches_what_it_sees() {
        let (look, r) = (Look::default(), Keys::new());
        let eye = room::lower(&look.lower(&r));
        let view = eye.before(&Mat::moved(0.0, 0.0, 0.0));
        let seen = [
            [-1.5 * PITCH, 0.0, TOP],
            [1.5 * PITCH, 0.3, TOP],
            [SLIDE[0], SLIDE[1], RIM],
            [SLIDE[0] + STEP, SLIDE[1], RIM],
            [LUG[0] - ROUND, LUG[1] + ROUND, -0.9],
            [LUG[0] - ROUND - 3.0, LUG[1] + ROUND, -0.9],
        ];
        for p in seen {
            let (x, y, _) = eye.spot(&view, p);
            let (a, b) = look.place(&r, (x, y));
            assert!((a - p[0]).abs() < 0.03 && (b - p[1]).abs() < 0.03, "{p:?}: {a} {b}");
            assert!(look.has(&r, (a, b)));
        }
    }
    #[test]
    fn as_keys_of_a_player() {
        let mut d = Desk::new();
        for key in [Buttons::Y, Buttons::X, Buttons::B, Buttons::A] {
            d.press(key, 3, 12);
        }
        assert!(d.out.iter().all(|o| matches!(o, Intent::Sound(..) | Intent::Sensors(_))), "only keys at first");
        d.press(Buttons::RIGHT, 3, 12);
        let song = d.toy.thing.song;
        d.press(Buttons::A, 3, 12);
        assert_eq!(d.asked(Intent::Star(song.0.unwrap(), !song.1)), 1);
        d.press(Buttons::Y, 3, 12);
        assert_eq!(d.asked(Intent::Toggle), 1);
        d.press(Buttons::B, 12, 12);
        assert_eq!(d.asked(Intent::Next), 1);
        // held, it puts the toy back and does nothing to the music
        d.press(Buttons::B, 40, 30);
        assert_eq!(d.asked(Intent::Next), 0);
        assert!(d.toy.back());
    }
    #[test]
    fn without_a_song_there_is_nothing_to_give_a_star() {
        let mut d = Desk::new();
        d.press(Buttons::RIGHT, 3, 12);
        d.demo.state = Playing::Nothing;
        d.go(Input::default(), 3);
        for _ in 0..5 {
            d.press(Buttons::A, 3, 12);
        }
        assert!(d.heard(&snd::BAR) == 5 && !d.out.iter().any(|o| matches!(o, Intent::Star(..))));
    }
    #[test]
    fn the_song_changes_while_a_key_is_down() {
        let mut d = Desk::new();
        d.press(Buttons::RIGHT, 3, 12);
        d.go(Input { keys: Buttons::A | Buttons::B, ..Input::default() }, 10);
        let first = d.demo.now().id;
        d.demo.at += 1;
        d.go(Input { keys: Buttons::A | Buttons::B, ..Input::default() }, 10);
        d.go(Input::default(), 20);
        let stars: Vec<_> = d.out.iter().filter(|o| matches!(o, Intent::Star(..))).cloned().collect();
        assert!(d.demo.now().id != first && matches!(stars[..], [Intent::Star(id, _)] if id == first));
        assert_eq!(d.asked(Intent::Next), 1);
    }
    /// What a finger has does not leap when that goes on over the next thing, which lies at another height.
    #[test]
    fn a_grip_keeps_its_height() {
        let look = Look::default();
        for (from, to) in
            [((52.0, 150.0), (52.0, 60.0)), ((280.0, 150.0), (280.0, 60.0)), ((210.0, 48.0), (180.0, 150.0))]
        {
            let mut r = Keys::new();
            let at = look.place(&r, from);
            assert!(look.has(&r, at));
            r.touch(ft_toys::Touch::Down(at.0, at.1));
            r.step(&ft_toys::Tune::default());
            let mut last = look.place(&r, from);
            for n in 1..=90 {
                let k = n as f32 / 90.0;
                let p = look.place(&r, (from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k));
                assert!((p.0 - last.0).abs() < 0.05 && (p.1 - last.1).abs() < 0.05, "{last:?} to {p:?}");
                last = p;
            }
        }
    }
    /// A pen of a child, seen as the screen reports it: gone for a picture or two in between, one or two points to and fro
    #[test]
    fn a_pen_that_bounces_and_trembles_is_one_press() {
        let mut d = Desk::new();
        d.press(Buttons::RIGHT, 3, 12);
        for n in 0..30 {
            for k in 0..9 {
                let touch = (k != 3 && k != 6).then_some((52.0 + (k % 3) as f32, 150.0 - (k % 2) as f32));
                d.go(Input { touch, ..Input::default() }, 1);
            }
            d.go(Input::default(), 5 + n % 7);
        }
        assert_eq!(d.asked(Intent::Toggle), 30);
    }
    #[test]
    fn the_lamp_breathes_with_the_music_and_does_not_blink() {
        let mut d = Desk::new();
        let glow = |d: &Desk| d.toy.rules().view().glow;
        let (mut last, mut low, mut high) = (glow(&d), 1.0f32, 0.0f32);
        for _ in 0..600 {
            d.demo.pass(17);
            d.go(Input::default(), 1);
            assert!((glow(&d) - last).abs() < 0.04, "{last} to {}", glow(&d));
            last = glow(&d);
            (low, high) = (low.min(last), high.max(last));
        }
        assert!(high - low > 0.08, "{low} to {high}");
    }
    /// Between two clicks of one switch four other sounds are heard: the click is another one all the same.
    #[test]
    fn no_contact_sounds_twice_the_same() {
        let mut d = Desk::new();
        for n in 0..150 {
            d.press([Buttons::B, Buttons::A, Buttons::B][n % 3], 3, 9);
        }
        for takes in [&snd::SNAP, &snd::BACK, &snd::BAR, &snd::BAR_BACK, &snd::CLICKY_DOWN, &snd::CLICKY_UP] {
            let heard: Vec<u16> = d
                .out
                .iter()
                .filter_map(|o| match o {
                    Intent::Sound(id, ..) if takes.contains(id) => Some(*id),
                    _ => None,
                })
                .collect();
            assert!(heard.len() >= 50 && heard.windows(2).all(|w| w[0] != w[1]), "{heard:?}");
        }
    }
    /// A pen on the name below the first cap: one comes out, another goes in, and that is another sound from then on.
    #[test]
    fn a_tap_on_a_name_changes_the_switch() {
        let mut d = Desk::new();
        d.go(Input { touch: Some((75.0, 198.0)), ..Input::default() }, 4);
        d.go(Input::default(), 80);
        assert_eq!((d.heard(&snd::PULL), d.heard(&snd::SEAT)), (1, 1));
        assert_eq!(d.toy.rules().view().kinds, [1, 1, 2, 3]);
        d.press(Buttons::Y, 3, 12);
        assert_eq!((d.heard(&snd::TACTILE_DOWN), d.heard(&snd::LINEAR_DOWN)), (1, 0));
    }
    /// The paper is not there before a slow press, and nothing on it is drawn that was not felt.
    #[test]
    fn only_a_slow_press_brings_the_paper() {
        let mut d = Desk::new();
        d.press(Buttons::Y, 3, 60);
        assert_eq!(d.toy.thing.paper, 0.0);
        for k in 0..60 {
            d.go(Input { pad: (0.0, -(k as f32) / 60.0), ..Input::default() }, 1);
        }
        d.go(Input::default(), 60);
        assert_eq!(d.toy.thing.paper, 1.0);
        let felt = d.toy.rules().view().traced.iter().filter(|t| t[0] > 3.5).count();
        assert_eq!(felt, 1, "{:?}", d.toy.rules().view().traced);
    }
    /// Writing has no depth. Where a cap stands before a name, the caps come after it; at rest they come first, which costs less.
    #[test]
    fn a_cap_covers_the_name_behind_it() {
        let hold = Look::default().lower(&Keys::new());
        let covers = |tip: f32| {
            let at = Mat::turn_x(tip);
            let eye = room::lower(&hold);
            let v = eye.before(&at);
            // the upper edges of the letters and of the cap as they are seen
            let [name, cap] = [[0.95, -1.20, RIM], [0.95, -0.69, 1.465]].map(|p| eye.spot(&v, p).1);
            (over_names(&eye, &at), cap > name)
        };
        assert_eq!(covers(0.0), (false, false));
        for k in 1..14 {
            let (says, is) = covers(k as f32 * 0.1);
            assert!(says || !is, "{k}");
        }
        assert_eq!(covers(0.9), (true, true));
        assert!(!covers(-0.6).0 && !covers(2.8).0);
    }
    /// The signs that are lit belong to the caps: from behind nothing of them shines through the case.
    #[test]
    fn no_lit_sign_shines_through_the_back() {
        let mut d = Desk::new();
        d.press(Buttons::RIGHT, 3, 40);
        let lit = |d: &mut Desk| {
            let (mut l, mut t) = (ft_draw::List::default(), Type::new());
            let m = Moment { model: &d.demo, dt: 0.017, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            d.toy.bottom(&m, &mut l, &mut t);
            l.cmds.iter().filter(|c| matches!(c, ft_draw::Cmd::Mesh { mesh, .. } if SIGNS.contains(mesh))).count()
        };
        assert!(lit(&mut d) > 0);
        for k in 0..60 {
            let touch = Some((8.0 + k as f32 * 5.0, 10.0));
            d.go(Input { touch, ..Input::default() }, 1);
        }
        d.go(Input::default(), 90);
        assert!(d.toy.is_turned());
        assert_eq!(lit(&mut d), 0);
    }
    /// Turned in the hand it is no player: a pen that comes down on the back or on the mat presses nothing.
    #[test]
    fn a_hand_that_turns_it_presses_nothing() {
        let mut d = Desk::new();
        d.press(Buttons::RIGHT, 3, 12);
        for k in 0..60 {
            let touch = Some((8.0 + k as f32 * 5.0, 10.0));
            d.go(Input { touch, ..Input::default() }, 1);
        }
        d.go(Input::default(), 90);
        assert!(d.toy.is_turned());
        d.asked(Intent::Toggle);
        d.go(Input { touch: Some((160.0, 120.0)), ..Input::default() }, 3);
        d.go(Input::default(), 20);
        assert!(d.out.iter().all(|o| !matches!(o, Intent::Toggle | Intent::Next | Intent::Prev | Intent::Star(..))));
    }
}
