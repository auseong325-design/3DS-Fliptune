// SPDX-License-Identifier: MIT
//! The leaflet that lies in the package of a toy: two or three lines about what one would not find out by touching. It lies there
//! when a toy is taken out for the first time ever, folds up with the first touch, and does not come again
//! (`Setting::Leaflets`: which ones have been seen).
use super::{bar::CREAM, room::smooth, Toy};
use crate::{art::cassette as art, build, scene::Moment, Input, Intent, Keys, Setting};
use alloc::{string::String, vec::Vec};
use ft_draw::{Align, Blend, Font, List, Rect, Rgba, Tex, Type};
use ft_text::{marks, turn};

/// Seconds: it waits until the thing lies there, unfolds, and folds up again
const WAITS: f32 = 0.35;
const OPENS: f32 = 0.30;
const FOLDS: f32 = 0.18;
/// Its foot, over the bar, or its head where that would lie on what it speaks of (`Toy::tips_above`), the height of a line, and what is left free above and below on each panel
const FOOT: f32 = 201.0;
const HEAD: f32 = 4.0;
const LINE: f32 = 14.0;
/// The longest line of a tip
const WIDE: f32 = 262.0;
const EDGE: f32 = 5.0;
/// How far a crease goes to the side: a paper that was folded does not lie flat
const CREASE: f32 = 2.0;
const INK: Rgba = Rgba::hex(0x463432);
const RED: Rgba = Rgba::hex(0xC22E2A);
/// All buttons that mean the toy
const ALL: u32 =
    Keys::A.0 | Keys::B.0 | Keys::X.0 | Keys::Y.0 | Keys::LEFT.0 | Keys::RIGHT.0 | Keys::UP.0 | Keys::DOWN.0;

#[derive(Default)]
pub struct Leaflet {
    /// Of which toy
    of: Option<u8>,
    tips: Vec<&'static str>,
    /// The tips in lines, once somebody has measured them, and the place of the paper
    panels: Vec<Vec<String>>,
    prepared: usize,
    at: Rect,
    above: bool,
    /// Seconds since it was put down
    age: f32,
    /// How much of it is open
    open: f32,
    gone: bool,
    /// The finger that came down on it is not meant for the toy
    mine: bool,
}
impl Leaflet {
    /// A toy lies there and has the hand. Gives whether something moves, and whether the finger belongs to the paper.
    pub fn step(&mut self, number: u8, toy: &dyn Toy, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> (bool, bool) {
        if self.of != Some(number) {
            let seen = m.model.setting(Setting::Leaflets) >> (number & 15) & 1 != 0;
            let tips = if seen { Vec::new() } else { toy.tips(m.model.words()) };
            *self = Leaflet { of: Some(number), gone: tips.is_empty(), tips, ..Leaflet::default() };
            self.above = toy.tips_above();
        }
        self.mine &= i.touch.is_some();
        if self.gone {
            self.open = (self.open - m.dt / FOLDS).max(0.0);
            return (self.open > 0.0, self.mine);
        }
        let was = self.open;
        self.age += m.dt;
        if self.age > WAITS {
            self.open = (self.open + m.dt / OPENS).min(1.0);
        }
        let (x, y) = i.pad;
        let hand = i.touch.is_some() || i.keys.0 & ALL != 0 || x * x + y * y > 0.25;
        // the pen that took the toy out of the drawer has not read anything
        if hand && self.open > 0.0 {
            self.gone = true;
            self.mine = i.touch.is_some_and(|(x, y)| self.at.has(x, y));
            out.push(Intent::Set(Setting::Leaflets, m.model.setting(Setting::Leaflets) | 1 << (number & 15)));
        }
        (self.open != was || self.age <= WAITS || self.gone, self.mine)
    }
    /// The toy goes back.
    pub fn put_away(&mut self) {
        *self = Leaflet::default();
    }
    fn measure(&mut self, t: &Type) {
        if self.panels.len() == self.tips.len() {
            return;
        }
        let cut = |s: &&'static str| -> Vec<String> {
            // a language with long words has a third line rather than a paper wider than the screen
            let fits = |r: &core::ops::Range<usize>| t.width(Font::Body, &s[r.clone()]) as f32 <= WIDE;
            let mut lines = build::even(t, Font::Body, s, WIDE, 2);
            for most in 3..=4 {
                if !lines.iter().all(fits) {
                    lines = build::even(t, Font::Body, s, WIDE, most);
                }
            }
            if let Some(r) = lines.iter().find(|r| !fits(r)) {
                marks::lost(s, 0, t.width(Font::Body, &s[r.clone()]) - WIDE as i32, "cut");
            }
            lines.into_iter().map(|r| turn::line(s, r).into_owned()).collect()
        };
        // Measure one fold per picture while the toy settles. If the first draw
        // was delayed, finish before the first visible edge of the paper.
        let left = &self.tips[self.panels.len()..];
        if self.open <= 0. && left.len() > 1 {
            self.panels.push(cut(&left[0]));
            return;
        }
        self.panels.extend(left.iter().map(cut));
        let wide = self.panels.iter().flatten().map(|s| t.width(Font::Body, s)).max().unwrap_or(0) as f32;
        let w = libm::ceilf((wide + 36.0) / 2.0) * 2.0;
        let h: f32 = self.panels.iter().map(|p| high(p)).sum();
        let y = if self.of == Some(super::PINWHEEL) {
            // Between the counter and the microphone.
            (170. - h).clamp(HEAD, 44.)
        } else if self.above {
            HEAD
        } else {
            FOOT - h
        };
        self.at = Rect::new(160.0 - w / 2.0, y, w, h);
    }
    pub fn draw(&mut self, l: &mut List, t: &mut Type) {
        self.measure(t);
        if self.open <= 0.0 {
            return;
        }
        // The first full picture used to unpack every unfamiliar letter
        // at once. Spread the same work over the 18 pictures of unfolding.
        if self.open < 1. && !self.gone {
            for c in self.panels.iter().flatten().flat_map(|s| s.chars()).skip(self.prepared).take(8) {
                t.prepare_letter(Font::Body, c);
                self.prepared += 1;
            }
        }
        let k = smooth(self.open);
        let Rect { x, y, w, h } = self.at;
        let mut y = if self.above { y } else { y + h * (1.0 - k) };
        let shade = Rect::new(x - 6.0, y - 4.0, w + 12.0, h * k + 12.0);
        l.nine(&art::SOFT, shade, Rgba([6, 26, 24, 130]).fade(k), 0.0);
        let paper = |dark: f32| CREAM.mix(Rgba::hex(0x9A8A70), dark + 0.5 * (1.0 - k));
        for (i, panel) in self.panels.iter().enumerate() {
            let high = high(panel) * k;
            // one panel looks to the light, the next one away from it
            let (from, to) = if i % 2 == 0 { (0.0, CREASE) } else { (CREASE, 0.0) };
            let (a, b) = if i % 2 == 0 { (paper(0.0), paper(0.10)) } else { (paper(0.20), paper(0.06)) };
            let at = [(x + from, y), (x + w - from, y), (x + to, y + high), (x + w - to, y + high)];
            l.quad(Tex::NONE, Blend::Alpha, at, [(0.0, 0.0); 4], [a, a, b, b], [0.0; 4]);
            if self.open >= 1.0 {
                let (point, from, side) = side(panel, w);
                l.stretch(&art::DISC, Rect::new(x + point, y + EDGE + 5.0, 5.0, 5.0), RED, 0.0);
                for (n, s) in panel.iter().enumerate() {
                    let row = Rect::new(x + from, y + EDGE + LINE * n as f32, w - 30.0, LINE);
                    t.label(l, Font::Body, row, side, INK, s);
                }
            }
            y += high;
        }
    }
}
/// Where the point of a tip stands on a paper so wide, where its lines have room, and to which side. In Arabic a tip begins on the
/// right, and so does its point.
fn side(panel: &[String], w: f32) -> (f32, f32, Align) {
    if panel.first().is_some_and(|s| turn::from_right(s)) {
        (w - 16.0, 7.0, Align::Right)
    } else {
        (11.0, 23.0, Align::Left)
    }
}
fn high(panel: &[String]) -> f32 {
    panel.len() as f32 * LINE + 2.0 * EDGE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Demo;

    #[test]
    fn the_water_game_does_not_unpack_all_its_letters_in_one_picture() {
        let mut t = Type::new();
        t.add(Font::Body, include_bytes!("../../../../assets/fonts/body.ftf").to_vec()).unwrap();
        let toy = super::super::toy(super::super::RINGS).unwrap();
        let mut p = Leaflet { tips: toy.tips(crate::Model::words(&Demo::new())), ..Default::default() };
        let mut batches = 0;
        for n in 1..=18 {
            t.begin();
            p.open = n as f32 / 18.;
            p.draw(&mut List::default(), &mut t);
            if !t.uploads().is_empty() {
                batches += 1;
                assert_ne!(n, 18, "all the ink arrives on the last picture");
            }
        }
        assert!(batches >= 2);
    }
    #[test]
    fn a_tip_begins_where_its_language_begins() {
        // the second line of an Arabic tip may begin with the name of a button: its paragraph says which way it runs
        let tip = "\u{627}\u{633}\u{62d}\u{628} X \u{644}\u{644}";
        let rows = [0..9, 9..tip.len()].map(|r| String::from(turn::line(tip, r)));
        assert_eq!(side(&rows, 200.0), (184.0, 7.0, Align::Right));
        assert_eq!(side(&rows[1..], 200.0).2, Align::Right);
        assert_eq!(side(&["Press X".into()], 200.0).2, Align::Left);
    }
    /// In every language that is there: no tip of any toy is wider than its paper, and the paper lies on the screen.
    #[test]
    fn a_fold_at_a_time_while_the_telephone_settles() {
        let mut t = Type::new();
        t.add(Font::Body, include_bytes!("../../../../assets/fonts/body.ftf").to_vec()).unwrap();
        let tips = super::super::toy(super::super::LYING).unwrap().tips(crate::Model::words(&Demo::new()));
        let mut late = Leaflet { tips: tips.clone(), open: 1., ..Leaflet::default() };
        late.measure(&t);
        assert!(tips.len() > 1);
        let mut early = Leaflet { tips, ..Leaflet::default() };
        for n in 1..=early.tips.len() {
            early.draw(&mut List::default(), &mut t);
            assert_eq!(early.panels.len(), n);
        }
        assert_eq!(early.at, late.at);
        assert_eq!(early.panels, late.panels);
    }
    #[test]
    fn every_language_has_room() {
        let mut t = Type::new();
        t.add(Font::Body, include_bytes!("../../../../assets/fonts/body.ftf").to_vec()).unwrap();
        let mut demo = Demo::new();
        demo.settings[Setting::Language as usize] = 2;
        let mut looked = 0;
        for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang")).unwrap().flatten() {
            let text = std::fs::read_to_string(f.path()).unwrap();
            let words: std::collections::BTreeMap<&str, &str> =
                text.lines().filter_map(|l| l.split_once('\t')?.1.split_once('\t')).collect();
            for number in 0..32 {
                let Some(toy) = super::super::toy(number) else { continue };
                let tips = toy.tips(crate::Model::words(&demo));
                let put = |s: &&'static str| {
                    words.get(s).map_or(*s, |w| if w.is_empty() { *s } else { w.to_string().leak() })
                };
                let mut p = Leaflet {
                    of: Some(number),
                    open: 1.,
                    tips: tips.iter().map(put).collect(),
                    above: toy.tips_above(),
                    ..Leaflet::default()
                };
                p.measure(&t);
                if tips.is_empty() {
                    continue;
                }
                if number == super::super::PINWHEEL {
                    assert!(p.at.y >= 40. && p.at.y + p.at.h <= 170., "{:?} {:?}", f.file_name(), p.at);
                }
                looked += tips.iter().filter(|s| words.get(*s).is_some_and(|w| !w.is_empty())).count();
                assert!(
                    p.at.x >= 0.0 && p.at.y >= HEAD && p.at.y + p.at.h <= FOOT,
                    "{:?} {number}: {:?}",
                    f.file_name(),
                    p.at
                );
            }
        }
        assert!(looked > 500, "{looked}");
    }
    #[test]
    fn it_does_not_lie_on_what_it_speaks_of() {
        let mut d = Demo::new();
        d.settings[Setting::Leaflets as usize] = 0;
        let mut t = Type::new();
        t.add(Font::Body, include_bytes!("../../../../assets/fonts/body.ftf").to_vec()).unwrap();
        // the key of the globe, the microphone, the pumps, the little window, the star on the strap
        for (toy, y) in [
            (super::super::GLOBE, 130.0),
            (super::super::PINWHEEL, 170.0),
            (super::super::RINGS, 118.0),
            (super::super::CAMERA, 66.0),
            (super::super::PHONE, 128.0),
        ] {
            let (thing, mut p) = (super::super::toy(toy).unwrap(), Leaflet::default());
            for _ in 0..60 {
                let m = Moment { model: &d, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
                p.step(toy, &*thing, &m, &Input::default(), &mut Vec::new());
                p.draw(&mut List::default(), &mut t);
            }
            assert!(p.open == 1.0 && !(p.at.y..p.at.y + p.at.h).contains(&y), "{toy}: {:?}", p.at);
        }
    }
    #[test]
    fn it_lies_there_once_and_the_first_touch_folds_it_up() {
        let mut d = Demo::new();
        d.settings[Setting::Leaflets as usize] = 0;
        let toy = super::super::toy(super::super::FLOPPY).unwrap();
        let mut t = Type::new();
        t.add(Font::Body, include_bytes!("../../../../assets/fonts/body.ftf").to_vec()).unwrap();
        let mut p = Leaflet::default();
        let mut go = |d: &mut Demo, p: &mut Leaflet, touch, n: u32| {
            let (mut out, mut last) = (Vec::new(), (false, false));
            for _ in 0..n {
                let m = Moment { model: d, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
                last = p.step(super::super::FLOPPY, &*toy, &m, &Input { touch, ..Input::default() }, &mut out);
                p.draw(&mut List::default(), &mut t);
                for o in out.drain(..) {
                    assert!(matches!(o, Intent::Set(Setting::Leaflets, _)));
                    d.obey(&o);
                }
            }
            last
        };
        // the pen that took the toy out is still down: the paper waits
        go(&mut d, &mut p, Some((160.0, 100.0)), 10);
        assert!(!p.gone);
        assert_eq!(go(&mut d, &mut p, None, 60), (false, false), "it lies there and nothing moves");
        assert!(p.open == 1.0 && p.at.w > 100.0 && p.at.x >= 0.0 && p.at.y > 60.0);
        // on the paper: the toy hears nothing of this finger until it is lifted
        let y = p.at.y + 8.0;
        assert!(go(&mut d, &mut p, Some((160.0, y)), 1).1);
        assert_eq!(go(&mut d, &mut p, Some((160.0, 20.0)), 30), (false, true));
        assert_eq!(go(&mut d, &mut p, None, 30), (false, false));
        assert_eq!(d.settings[Setting::Leaflets as usize], 1 << super::super::FLOPPY);
        p.put_away();
        go(&mut d, &mut p, None, 60);
        assert!(p.open == 0.0 && p.gone, "never again");
        // until the settings show them once more; beside the paper the finger is for the toy
        d.settings[Setting::Leaflets as usize] = 0;
        p.put_away();
        go(&mut d, &mut p, None, 60);
        assert!(p.open == 1.0 && !go(&mut d, &mut p, Some((160.0, 20.0)), 1).1 && p.gone);
    }
}
