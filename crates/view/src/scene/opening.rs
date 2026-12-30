// SPDX-License-Identifier: MIT
//! The promo's ink, coloured dots and travelling reflection, then the live music box.
//! One clock drives the key, pins, ink, red 3 and fade on both screens.
use crate::art::{face, face_snd};
use ft_draw::{texels, Align, Blend, Font, List, Look, Mat, Rect, Rgba, Sprite, Tex, Type};

#[path = "opening_art.rs"]
mod art;

/// The first bell finds the box solid. The second lights the drum and the red 3.
const BELL: [f32; 2] = [0.702, 0.786];
const SHINE: f32 = 0.45;
const STAY: f32 = 158.0 / 60.0;
const AWAY: [f32; 2] = [36.0 / 60.0, 0.35];
const TOUCHED: [f32; 2] = [0.05, 0.05];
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
        if self.touched {
            self.gone += dt / TOUCHED[usize::from(self.gone >= 1.0)];
        } else {
            // Keep frame 158 at full light, including when an update crosses this boundary.
            let fading = (self.time - STAY).max(0.0);
            self.gone = (fading / AWAY[0]).min(1.0) + (fading - AWAY[0]).max(0.0) / AWAY[1];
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
        let tick = self.time * 60.0;
        let n = (tick + 0.5) as u16;
        // One dot in the promo is 0.446 of one point in the native 400 x 240 camera.
        // Draw to texel edges, so the two halves of a dot frame share one exact seam.
        let cell = |l: &mut List, tex, i: u16, w, h, rect: Rect, opacity| {
            let sprite = Sprite { tex, x: i % 5 * w, y: i / 5 * h, w, h, scale: 1 };
            let (x, y, r, b) = (rect.x, rect.y, rect.x + rect.w, rect.y + rect.h);
            l.quad(
                tex,
                Blend::Alpha,
                [(x, y), (r, y), (x, b), (r, b)],
                texels(&sprite),
                [Rgba::WHITE.fade(opacity); 4],
                [0.0; 4],
            );
        };
        let dot = 1.0 / 0.446;
        let square = Rect::new(200.0 - 50.0 * dot, 120.0 - 50.0 * dot, 100.0 * dot, 100.0 * dot);
        if n < 21 {
            cell(l, face::INK, n, 100, 100, square, 1.0);
        } else if n < 33 {
            for row in 0..2 {
                let y = 120.0 + (row as f32 - 1.0) * 48.0 * dot;
                let half = Rect::new(200.0 - 44.0 * dot, y, 88.0 * dot, 48.0 * dot);
                cell(l, face::DOTS, (n - 21) * 2 + row, 88, 48, half, 1.0);
            }
        } else {
            // The first 3D pictures include the score changing on the lid and the moving
            // brass reflection. Ease into real binocular depth without a change of angle.
            let live = ease(tick, 50.0, 58.0);
            if live > 0.0 {
                let mut camera = art::CAMERA;
                camera.eyes *= ease(tick, 52.0, 70.0);
                l.camera(camera);
                let turn = ((tick - 52.0) * 1.30).to_radians();
                for p in &PARTS {
                    l.look(&p.light);
                    let at = Mat::moved(p.at[0], p.at[1], p.at[2]) * Mat::turn_x(turn * p.turns);
                    l.mesh(p.mesh, 0, face::SKIN, &at, Rgba::WHITE);
                }
                for (edges, behind) in [(art::EDGE, Rgba::BLACK), (art::SHEET, Rgba::hex(0x102C3A))] {
                    for e in edges {
                        line(l, &e.map(|[x, y, z]| [x, y, z, 0]), 1.0, (0.0, 0.0), 2.4, Blend::Alpha, behind);
                    }
                }
            }
            if n < 58 {
                cell(l, face::RESOLVE, n - 33, 200, 200, square, 1.0 - live);
            }
        }
    }
    fn name(&self, l: &mut List, t: &mut Type) {
        let (now, s) = (self.time, &face::NAME);
        let (x, y) = ((320 - s.w as i32) as f32 / 2.0, if self.version.is_empty() { 103.0 } else { 92.0 });
        let x = libm::floorf(x);
        let light = grey(ease(now, 0.56, BELL[0]));
        l.sprite(s, x, y, light, 0.0);
        if (0.56..BELL[1] + SHINE).contains(&now) {
            // Cell zero keeps the 3 cream until the second bell. Pick by time, even after a missed frame.
            let frame = ((now - BELL[1]).max(0.0) * 60.0 + 0.5) as u16;
            let cell = reflection(frame);
            let [a, b, c, d] = texels(&cell);
            let (x, y) = (x + 1.0, y + 5.0);
            let (w, h) = (cell.h as f32, cell.w as f32);
            let at = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)];
            l.quad(cell.tex, Blend::Alpha, at, [a, c, b, d], [light; 4], [0.0; 4]);
        }
        let c = Rgba::WHITE.fade(1.0 - ease(now, 0.58, BELL[1]));
        for p in art::NAME {
            line(l, p, now * 1000.0, (x + 1.0, y + 1.0), 2.4, Blend::Add, c);
        }
        if self.version.is_empty() {
            return;
        }
        let c = Rgba::hex(0x8A8A92).fade(ease(now, BELL[1], 0.9));
        t.draw_in(l, Font::Small, Rect::new(0.0, y + 46.0, 320.0, 16.0), Align::Middle, c, self.version);
    }
}

/// The 13 by 22 cells are transposed to fit beside and below the name. See art/face/word.py.
fn reflection(frame: u16) -> Sprite {
    let (sheet, n, cols) = if frame < 12 { (face::THREE_FIRST, frame, 6) } else { (face::THREE_LAST, frame - 12, 4) };
    Sprite { x: sheet.x + n % cols * 22, y: sheet.y + n / cols * 13, w: 22, h: 13, ..sheet }
}

struct Part {
    mesh: Tex,
    light: Look,
    at: [f32; 3],
    turns: f32,
}
const fn still(mesh: Tex, light: Look) -> Part {
    Part { mesh, light, at: [0.0; 3], turns: 0.0 }
}
const PARTS: [Part; 7] = [
    still(face::LACQUER, LACQUER),
    Part { at: art::KEY_AT, turns: -0.5, ..still(face::KEY, BRASS) },
    still(face::BRASS, BRASS),
    Part { at: art::DRUM_AT, turns: 1.0, ..still(face::DRUM, BRASS) },
    still(face::STEEL, STEEL),
    still(face::VELVET, LACQUER),
    still(face::CARD, PAPER),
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
        assert!((3.60..3.66).contains(&all), "{all}");
        for before in [0, 20, 33, 42, 54, 80, 158, 174, 205] {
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
    fn only_the_three_turns_red_on_the_last_bell() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/face.ftg");
        let mut chip = ft_soft::Chip::new();
        chip.load(crate::art::FACE, &ft_draw::Group::parse(std::fs::read(file).unwrap()).unwrap());
        let name = |time| {
            let mut l = List::default();
            l.clear(Rgba::BLACK);
            let mut o = Opening::new("1.0", false);
            o.time = time;
            o.name(&mut l, &mut Type::new());
            chip.draw(&l, 320, 130, 0.0)
        };
        let (start, end) = (name(BELL[1]), name(BELL[1] + SHINE));
        let x = (320 - face::NAME.w as usize) / 2;
        let green = |im: &ft_soft::Image, y| im.at(x + 3, y)[1];
        let cream = start.at(x + 19, 97);
        assert!(cream[1] > 200);
        assert_eq!(start.at(x + 3, 97), cream);
        assert_eq!(start.at(x + 3, 115), cream);
        assert!(green(&end, 97) < 70);
        // The reflection travels from left to right and passes the foot after the top.
        let before = name(BELL[1] + 0.225);
        let glint = name(BELL[1] + 0.250);
        assert!(green(&glint, 115) > green(&before, 115) + 15);
        assert!(green(&glint, 115) > green(&glint, 97) + 50);
        for n in 0..28 {
            let cell = reflection(n);
            assert_eq!(cell.tex, face::NAME.tex);
            let im = name(BELL[1] + n as f32 / 60.0);
            for y in 0..end.h {
                for u in 0..end.w {
                    if start.at(u, y) == end.at(u, y) {
                        assert_eq!(im.at(u, y), end.at(u, y), "frame {n} at {u},{y}");
                    }
                }
            }
        }
    }
    #[test]
    fn one_clock_carries_the_drum_and_key_through_the_fade() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/face.ftg");
        let mut chip = ft_soft::Chip::new();
        chip.load(crate::art::FACE, &ft_draw::Group::parse(std::fs::read(file).unwrap()).unwrap());
        let mut o = Opening::new("", false);
        for n in [0, 20, 21, 32, 33, 42, 47, 50, 53, 57, 58, 70, 158, 185, 193] {
            o.time = n as f32 / 60.0;
            let mut l = List::default();
            l.clear(Rgba::BLACK);
            o.music_box(&mut l);
            assert!(chip.missing(&l).is_empty(), "frame {n}");
            let mut moving = 0;
            for cmd in &l.cmds {
                if let ft_draw::Cmd::Mesh { mesh, at, .. } = *cmd {
                    let p = PARTS.iter().find(|p| p.mesh == mesh).unwrap();
                    if p.turns == 0.0 {
                        continue;
                    }
                    let angle = ((o.time * 60.0 - 52.0) * 1.30).to_radians() * p.turns;
                    assert_eq!(l.mats[at as usize], Mat::moved(p.at[0], p.at[1], p.at[2]) * Mat::turn_x(angle));
                    moving += 1;
                }
            }
            assert_eq!(moving, if n > 50 { 2 } else { 0 });
            if n > 50 {
                assert_eq!(l.cameras[0].view, art::CAMERA.view);
            }
        }
    }
    #[test]
    fn no_fixed_stroke_on_the_turning_key() {
        // In sixteenths of a screen pixel the bow sweeps this area, clear of the case.
        for &[x, y, _] in art::EDGE.iter().flatten() {
            assert!(!(125 * 16..142 * 16).contains(&x) || !(178 * 16..213 * 16).contains(&y));
        }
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
        for p in art::NAME {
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
