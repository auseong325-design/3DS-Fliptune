// SPDX-License-Identifier: MIT
//! The first second: the music box drawn in light, then in colour, with name and version.
//!
//! The lines come from the model itself (`art/face`), so they lie exactly where the solid thing appears a moment later.
use crate::art::{face, face_snd};
use ft_draw::{Align, Blend, Font, List, Look, Mat, Rect, Rgba, Tex, Type};

#[path = "opening_art.rs"]
mod art;

/// When the two bells of the music come, in seconds: the light goes on with the first, the version comes with the second
const BELL: [f32; 2] = [0.702, 0.786];
/// All is there after 0.9 s, then it stays a moment.
const STAY: f32 = 1.2;
/// Seconds until the box is gone, slowly while the bells ring out, and until the first screen is there; the same when somebody
/// touches the console
const AWAY: [f32; 2] = [0.55, 0.35];
const TOUCHED: [f32; 2] = [0.05, 0.05];
/// How far the drum has turned when the picture is gone
const TURN: f32 = 0.42;
/// Steps that only begin: the first is as long as reading the files, the second as long as the chip took to get the pictures.
const STILL: u8 = 2;

pub struct Opening {
    version: &'static str,
    music: bool,
    /// So many steps are left that only begin
    still: u8,
    /// Seconds since the first line
    time: f32,
    /// 0 to 1: it grows dark; to 2: the first screen comes
    gone: f32,
    touched: bool,
}
/// How far `t` is on the way from `from` to `to`, 0 to 1, with a soft start and end
fn ease(t: f32, from: f32, to: f32) -> f32 {
    let k = ((t - from) / (to - from)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}
fn grey(k: f32) -> Rgba {
    Rgba::BLACK.mix(Rgba::WHITE, k)
}
impl Opening {
    /// `version`: `1.0.0`; `sound`: with music
    pub fn new(version: &'static str, sound: bool) -> Self {
        Opening { version, music: sound, still: STILL, time: 0.0, gone: 0.0, touched: false }
    }
    /// False when it is over. `touched`: any button or finger, ends it softly.
    pub fn step(&mut self, dt: f32, touched: bool) -> bool {
        let dt = if self.still > 0 && !touched { 0.0 } else { dt.clamp(0.0, 0.1) };
        self.still = if touched { 0 } else { self.still.saturating_sub(1) };
        self.time += dt;
        self.touched |= touched;
        if self.touched || self.time > STAY {
            let [dark, light] = if self.touched { TOUCHED } else { AWAY };
            self.gone += dt / if self.gone < 1.0 { dark } else { light };
        }
        self.gone < 2.0
    }
    /// False before the first step
    pub fn begun(&self) -> bool {
        self.still < STILL
    }
    /// The sound to begin with this step, if any
    pub fn sound(&mut self) -> Option<u16> {
        (self.still == 0 && core::mem::take(&mut self.music)).then_some(face_snd::MUSIC)
    }
    /// 0 to 1: how much of the first screen shows through at the end. Above 0 that one has to be in the lists before `draw`.
    pub fn through(&self) -> f32 {
        (self.gone - 1.0).clamp(0.0, 1.0)
    }
    pub fn draw(&mut self, _depth: f32, top: &mut List, bottom: &mut List, t: &mut Type) {
        if self.gone < 1.0 {
            top.clear(Rgba::BLACK);
            bottom.clear(Rgba::BLACK);
            self.music_box(top);
            self.name(bottom, t);
        }
        let dark = Rgba::BLACK.fade(if self.gone < 1.0 { ease(self.gone, 0.0, 1.0) } else { 1.0 - self.through() });
        for l in [top, bottom] {
            l.rect(Rect::new(0.0, 0.0, 400.0, 240.0), dark, 0.0);
        }
    }
    fn music_box(&self, l: &mut List) {
        let now = self.time;
        if now > PARTS[0].when {
            l.camera(art::CAMERA);
            let lit = ease(now, BELL[0] - 0.02, BELL[1] + 0.02);
            let turn = TURN * ease(now, BELL[0], STAY + AWAY[0]);
            for p in &PARTS {
                l.look(&look(p.stuff, lit));
                let at = Mat::moved(p.at[0], p.at[1], p.at[2]) * Mat::turn_x(turn * p.turns);
                l.mesh(p.mesh, 0, face::SKIN, &at, grey(ease(now, p.when, p.when + 0.1)));
            }
            // The chip draws solid things with steps at their edge: a soft line in the colour behind it takes them away
            let lining = Rgba::BLACK.mix(Rgba::hex(0x102C3A), ease(now, VELVET, VELVET + 0.1));
            for (edges, behind) in [(art::EDGE, Rgba::BLACK), (art::SHEET, lining)] {
                for e in edges {
                    line(l, &e.map(|[x, y, z]| [x, y, z, 0]), 1.0, (0.0, 0.0), 2.4, Blend::Alpha, behind);
                }
            }
        }
        let c = Rgba::WHITE.fade(1.0 - ease(now, 0.54, BELL[0]));
        for p in art::LINES {
            line(l, p, now * 1000.0, (0.0, 0.0), 2.6, Blend::Add, c);
        }
    }
    fn name(&self, l: &mut List, t: &mut Type) {
        let (now, s) = (self.time, &face::NAME);
        let (x, y) = ((320 - s.w as i32) as f32 / 2.0, 92.0);
        let x = libm::floorf(x);
        l.sprite(s, x, y, grey(ease(now, 0.56, BELL[0])), 0.0);
        let c = Rgba::WHITE.fade(1.0 - ease(now, 0.58, BELL[1]));
        for p in art::NAME {
            line(l, p, now * 1000.0, (x + 1.0, y + 1.0), 2.4, Blend::Add, c);
        }
        let c = Rgba::hex(0x8A8A92).fade(ease(now, BELL[1], 0.9));
        t.draw_in(l, Font::Small, Rect::new(0.0, y + 46.0, 320.0, 16.0), Align::Middle, c, self.version);
    }
}

#[derive(Clone, Copy)]
enum Stuff {
    Lacquer,
    Paper,
    Steel,
    Brass,
}
/// When the lining of the lid gets its colour, in seconds
const VELVET: f32 = 0.57;
struct Part {
    mesh: Tex,
    /// Seconds: here its colour begins to come
    when: f32,
    stuff: Stuff,
    at: [f32; 3],
    /// How much it turns with the drum
    turns: f32,
}
const fn still(mesh: Tex, when: f32, stuff: Stuff) -> Part {
    Part { mesh, when, stuff, at: [0.0; 3], turns: 0.0 }
}
/// In the order in which they get their colour: what stands in front of something else comes before it. Until then a part is as
/// black as the ground, and would be a hole in what is behind it.
const PARTS: [Part; 7] = [
    still(face::LACQUER, 0.46, Stuff::Lacquer),
    Part { at: art::KEY_AT, turns: -0.5, ..still(face::KEY, 0.47, Stuff::Brass) },
    still(face::BRASS, 0.49, Stuff::Brass),
    Part { at: art::DRUM_AT, turns: 1.0, ..still(face::DRUM, 0.52, Stuff::Brass) },
    still(face::STEEL, 0.54, Stuff::Steel),
    still(face::VELVET, VELVET, Stuff::Lacquer),
    still(face::CARD, 0.60, Stuff::Paper),
];
const PAPER: Look = Look {
    around: [0.40, 0.395, 0.395],
    key: [-0.36, 0.58, 0.73],
    key_rgb: [0.58, 0.56, 0.50],
    fill: [0.62, -0.28, 0.73],
    fill_rgb: [0.30, 0.295, 0.29],
    shine: 0.7,
    power: 36.0,
    room: face::ROOM,
    mirror: 0.9,
    facing: 0.06,
};
/// Brass wires lie in it, so it is painted darker and stands in more light.
const LACQUER: Look = Look {
    around: [0.53, 0.52, 0.53],
    key_rgb: [0.77, 0.73, 0.65],
    fill_rgb: [0.40, 0.39, 0.40],
    shine: 0.75,
    ..PAPER
};
const STEEL: Look = Look {
    around: [0.22, 0.20, 0.20],
    key: [-0.05, 0.90, 0.42],
    shine: 0.8,
    power: 14.0,
    mirror: 0.5,
    facing: 1.0,
    ..PAPER
};
const BRASS: Look =
    Look { around: [0.17, 0.17, 0.16], key_rgb: [0.70, 0.64, 0.49], shine: 0.7, room: face::GOLD, ..STEEL };
/// From flat colours (`lit` 0) to full light
fn look(stuff: Stuff, lit: f32) -> Look {
    let full = match stuff {
        Stuff::Lacquer => LACQUER,
        Stuff::Paper => PAPER,
        Stuff::Steel => STEEL,
        Stuff::Brass => BRASS,
    };
    Look {
        around: full.around.map(|v| 0.8 + (v - 0.8) * lit),
        key_rgb: full.key_rgb.map(|v| v * lit),
        fill_rgb: full.fill_rgb.map(|v| v * lit),
        mirror: full.mirror * lit,
        ..full
    }
}

/// A line as far as the pen has come: `p` holds x, y, z in 1/16 of a point and the millisecond when the pen passes, `now` is in
/// milliseconds as well.
fn line(l: &mut List, p: &[[i16; 4]], now: f32, at: (f32, f32), wide: f32, how: Blend, c: Rgba) {
    if c.0[3] == 0 {
        return;
    }
    let place = |q: [i16; 4]| [q[0] as f32 / 16.0 + at.0, q[1] as f32 / 16.0 + at.1, q[2] as f32 / 16.0];
    // half the line's width, at right angles to the way from a to b
    let side = |a: [f32; 3], b: [f32; 3]| {
        let (x, y) = (b[0] - a[0], b[1] - a[1]);
        let k = wide / 2.0 / libm::sqrtf(x * x + y * y).max(0.01);
        (-y * k, x * k)
    };
    // the light is brightest where the pen has just been
    let fresh = |t: f32| c.fade(1.0 - 0.35 * ((now - t) / 90.0).clamp(0.0, 1.0));
    let mut before = None;
    for (i, w) in p.windows(2).enumerate() {
        let (from, to) = (w[0][3] as f32, w[1][3] as f32);
        if from >= now {
            break;
        }
        let (a, b) = (place(w[0]), place(w[1]));
        let s = side(a, b);
        let k = if to > now { (now - from) / (to - from) } else { 1.0 };
        let e: [f32; 3] = core::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
        // the ends of two pieces meet; the pen's own end is straight
        let start = before.unwrap_or(s);
        let end = p.get(i + 2).filter(|_| to <= now).map_or(s, |q| corner(s, side(b, place(*q))));
        let (c0, c1) = (fresh(from), fresh(to.min(now)));
        l.quad(
            face::LINE,
            how,
            [
                (a[0] - start.0, a[1] - start.1),
                (e[0] - end.0, e[1] - end.1),
                (a[0] + start.0, a[1] + start.1),
                (e[0] + end.0, e[1] + end.1),
            ],
            [(4.0, 0.0), (4.0, 0.0), (4.0, 16.0), (4.0, 16.0)],
            [c0, c1, c0, c1],
            [a[2], e[2], a[2], e[2]],
        );
        before = Some(end);
    }
}
/// Where the edges of two pieces of a line meet
fn corner(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let (x, y) = (a.0 + b.0, a.1 + b.1);
    let k = 2.0 * (a.0 * a.0 + a.1 * a.1) / (x * x + y * y).max(a.0 * a.0 + a.1 * a.1);
    (x * k, y * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(o: &mut Opening, touched: bool) -> f32 {
        let mut n = 1;
        while o.step(1.0 / 60.0, touched) {
            n += 1;
            assert!(n < 600);
        }
        n as f32 / 60.0
    }
    #[test]
    fn ends_by_itself_or_when_touched() {
        let mut o = Opening::new("1.0.0", true);
        let all = seconds(&mut o, false);
        assert!((2.0..2.2).contains(&all), "{all}");
        for before in [0, 20, 54, 80, 90] {
            let mut o = Opening::new("1.0.0", true);
            (0..2).for_each(|_| _ = o.step(1.0, false));
            (0..before).for_each(|_| assert!(o.step(1.0 / 60.0, false)));
            assert!(seconds(&mut o, true) <= 0.12, "after {before} pictures");
        }
    }
    #[test]
    fn sound_begins_once_and_only_if_wanted() {
        let mut o = Opening::new("1.0.0", true);
        let mut heard = |seconds| {
            o.step(seconds, false);
            (o.sound(), o.time)
        };
        assert_eq!(
            [heard(3.0), heard(0.2)],
            [(None, 0.0), (Some(face_snd::MUSIC), 0.0)],
            "with the first line, not before"
        );
        assert_eq!(heard(0.016), (None, 0.016));
        let mut o = Opening::new("1.0.0", false);
        (0..200).for_each(|_| assert_eq!((o.step(0.016, false), o.sound()).1, None));
    }
    #[test]
    fn every_moment_can_be_drawn() {
        let (mut top, mut bottom, mut t) = (List::default(), List::default(), Type::new());
        let mut o = Opening::new("1.0.0-alpha.1", false);
        while o.step(1.0 / 60.0, false) {
            if o.through() > 0.0 {
                // the first screen: the picture must not clear it away
                top.clear(Rgba::WHITE);
            }
            o.draw(1.0, &mut top, &mut bottom, &mut t);
            assert_eq!(top.ground == Rgba::WHITE, o.through() > 0.0);
        }
    }
    #[test]
    fn lines_are_drawn_from_their_beginning_to_their_end() {
        for p in art::LINES.iter().chain(art::NAME) {
            assert!(p.windows(2).all(|w| w[0][3] <= w[1][3]) && p[p.len() - 1][3] <= 500);
        }
        let mut l = List::default();
        let pieces = |l: &List| l.verts.len() / 6;
        let p = [[0, 0, 0, 0], [160, 0, 0, 100], [160, 160, 0, 200]];
        for (now, n) in [(50.0, 1), (100.0, 1), (150.0, 2), (900.0, 2)] {
            l.clear(Rgba::BLACK);
            line(&mut l, &p, now, (0.0, 0.0), 2.0, Blend::Add, Rgba::WHITE);
            assert_eq!(pieces(&l), n, "{now} ms");
        }
    }
}
