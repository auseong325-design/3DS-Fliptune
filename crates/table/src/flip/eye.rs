// SPDX-License-Identifier: GPL-3.0-only
//! The camera draws, leaf after leaf: what it sees lies on the leaf on top, with the one before shining through, and what it takes
//! becomes dots of the ink in the hand.
use super::pad::{HIGH, PLANE, WIDE};
use crate::work::{self, Asked};
use alloc::vec::Vec;
use ft_base::Res;
use ft_view::{
    model::{Eye, Seeing, Shoot, Shot},
    scene::Moment,
    Intent,
};

/// The part of the picture that fits on a leaf, in points of its 400 x 240
pub const PART: (f32, f32) = (320.0, 240.0);

#[derive(Default)]
pub struct Camera {
    eye: Eye,
    pub seeing: Seeing,
    /// Milliseconds since a picture was asked for
    asked: Option<u32>,
    /// It is being turned into dots.
    dots: Option<Asked<Res<Vec<u8>>>>,
    pub failed: bool,
}
impl Camera {
    pub fn is_on(&self) -> bool {
        self.eye != Eye::Off
    }
    /// Which one is open: true for the two outside
    pub fn outer(&self) -> Option<bool> {
        self.is_on().then_some(self.eye == Eye::Outer)
    }
    pub fn sees(&self) -> bool {
        matches!(self.seeing, Seeing::Yes(_))
    }
    pub fn opens(&mut self, out: &mut Vec<Intent>) {
        *self = Camera { eye: Eye::Outer, ..Camera::default() };
        out.push(Intent::Eye(self.eye));
    }
    pub fn turns(&mut self, out: &mut Vec<Intent>) {
        self.eye = if self.eye == Eye::Outer { Eye::Inner } else { Eye::Outer };
        (self.asked, self.dots) = (None, None);
        out.push(Intent::Eye(self.eye));
    }
    pub fn closes(&mut self, out: &mut Vec<Intent>) {
        if self.is_on() {
            out.push(Intent::Eye(Eye::Off));
        }
        *self = Camera::default();
    }
    /// False: it is not ready, or still busy with the last one.
    pub fn takes(&mut self, out: &mut Vec<Intent>) -> bool {
        let can = self.sees() && self.asked.is_none() && self.dots.is_none();
        if can {
            self.asked = Some(0);
            out.push(Intent::Shoot(Shoot::Grey));
        }
        can
    }
    /// The picture, and whether there is something new to be seen
    pub fn step(&mut self, m: &Moment, dt: u32, out: &mut Vec<Intent>) -> (Option<Vec<u8>>, bool) {
        if !self.is_on() {
            return (None, false);
        }
        let was = core::mem::replace(&mut self.seeing, m.model.eye());
        let mut draw = was != self.seeing;
        self.failed = matches!(self.seeing, Seeing::Failed(_));
        if let Some(o) = &self.dots {
            let done = o.take();
            if done.is_some() || o.is_over() {
                self.dots = None;
                return (done.and_then(Res::ok), true);
            }
        }
        let Some(ms) = &mut self.asked else { return (None, draw) };
        *ms += dt;
        let late = *ms > 2500 || self.failed;
        match m.model.shot() {
            Some(Shot::Grey(v)) => self.dots = Dots::new(v).map(|mut d| work::steps(out, move |_| Ok(d.step()))),
            None if !late => return (None, draw),
            _ => draw = true,
        }
        self.asked = None;
        (None, draw)
    }
}
/// Dark, middle and light become ink, two patterns, and paper. What is dark and what is light depends on the picture itself. A few
/// rows at a time, beside the pictures: all of it at once would hold up the screen.
struct Dots {
    grey: Vec<u8>,
    out: Vec<u8>,
    y: usize,
    /// The darkest that counts, and how far it is from there to the lightest
    low: u32,
    span: u32,
}
impl Dots {
    fn new(grey: Vec<u8>) -> Option<Dots> {
        let out = ft_base::room::zeros::<u8>(PLANE).ok()?;
        (grey.len() == 400 * 240).then_some(Dots { grey, out, y: 0, low: 0, span: 0 })
    }
    fn at(&self, x: usize, y: usize) -> u32 {
        let (u, v) = (40 + x * 5 / 4, y * 5 / 4);
        let (g, i) = (&self.grey, v.min(238) * 400 + u.min(398));
        (g[i] as u32 + g[i + 1] as u32 + g[i + 400] as u32 + g[i + 401] as u32) / 4
    }
    fn measure(&mut self) {
        let mut many = [0u32; 32];
        (0..HIGH).step_by(6).for_each(|y| (0..WIDE).step_by(5).for_each(|x| many[self.at(x, y) as usize / 8] += 1));
        let all = many.iter().sum::<u32>();
        let level = |part: u32| {
            let mut sum = 0;
            let i = many.iter().position(|n| {
                sum += n;
                sum * 100 >= all * part
            });
            i.unwrap_or(0) as u32 * 8
        };
        self.low = level(4);
        self.span = (level(96) + 8).saturating_sub(self.low).max(48);
    }
    fn step(&mut self) -> Option<Vec<u8>> {
        if self.y == 0 {
            self.measure();
        }
        let from = self.y;
        self.y = (from + 24).min(HIGH);
        for y in from..self.y {
            for x in 0..WIDE {
                let ink = match self.at(x, y).saturating_sub(self.low) * 100 / self.span {
                    0..26 => true,
                    26..46 => (x + y) % 2 == 0,
                    46..62 => y % 2 == 0 && (x + y / 2) % 2 == 0,
                    _ => false,
                };
                self.out[y * 32 + x / 8] |= (ink as u8) << (x % 8);
            }
        }
        (self.y == HIGH).then(|| core::mem::take(&mut self.out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_picture_becomes_dots() {
        let dots = |g: &[u8]| Dots::new(g.to_vec()).map(|mut d| (0..8).find_map(|_| d.step()).unwrap());
        let grey: Vec<u8> = (0..400 * 240).map(|i| (i % 400 * 255 / 399) as u8).collect();
        let d = dots(&grey).unwrap();
        let row = |x: usize| (0..8).map(|y| (d[(80 + y) * 32 + x / 8]).count_ones()).sum::<u32>();
        assert_eq!((row(0), row(240)), (64, 0));
        assert!((1..8).all(|i| row(i * 32) <= row(i * 32 - 32)));
        assert!(dots(&grey[1..]).is_none() && dots(&vec![7; 400 * 240]).is_some());
    }
}
