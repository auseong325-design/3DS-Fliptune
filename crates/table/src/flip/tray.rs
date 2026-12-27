// SPDX-License-Identifier: GPL-3.0-only
//! What lies beside the pad: three felt pens, the paint tin, the eraser and the scissors, the notes, the way back, and the button of
//! the film. A leaf takes two inks. The pen that has no room on it any more has gone down into the tray.
use super::{
    pad::{Nib, Tone},
    prints::ink,
};
use crate::{
    art::{flip as own, paint as art},
    kit::{self, toward, Did, Hand, Press, TOOLS},
};
use ft_draw::{Rect, Rgba, Sprite};
use ft_view::{input::Phase, scene::Moment};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// With ink 0, 1 or 2
    Pen(u8),
    Bucket,
    Eraser,
    Scissors,
}
const TOOLSET: [Tool; 6] = [Tool::Pen(0), Tool::Pen(1), Tool::Pen(2), Tool::Bucket, Tool::Eraser, Tool::Scissors];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Took,
    Undo,
    Redo,
    Notes,
    Play,
    Back,
    /// The other camera
    Turn,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    Play,
    Pause,
    /// The camera is open: a picture is taken.
    Shutter,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Tool(u8),
    Notes,
    Undo,
    Play,
    Turn,
}
const APART: f32 = 28.0;
pub const NOTES: Rect = Rect::new(203.0, 202.0, 30.0, 36.0);
/// Where the pens are, as long as the camera draws
const TURN: Rect = Rect::new(74.0, 204.0, 88.0, 28.0);
const UNDO: Rect = Rect::new(234.0, 202.0, 32.0, 36.0);
const PLAY: Rect = Rect::new(268.0, 205.0, 48.0, kit::HIGH);
const HIGHER: f32 = 15.0;
/// Widths of the pens and of the eraser
const PENS: [u8; 4] = [1, 2, 4, 8];
const RUBS: [u8; 4] = [4, 10, 20, 36];
const TONES: [Tone; 3] = [Tone::Full, Tone::Half, Tone::Light];
/// The strip on which width and pattern are chosen, and one place on it
const STRIP: Rect = Rect::new(36.0, 158.0, 230.0, 34.0);
const CELL: f32 = 32.0;

pub struct Tray {
    pub tool: Tool,
    /// The pen that was used last: its ink is that of the tin
    pub ink: u8,
    before: Tool,
    /// The camera is open, the outer one or the inner one.
    pub outer: Option<bool>,
    /// Places in `PENS` and `RUBS`
    pub wide: [u8; 2],
    pub tone: Tone,
    press: Press<Spot>,
    back: kit::Tray,
    lift: [f32; 6],
    /// How far the strip is out, and seconds until it goes
    strip: (f32, f32),
    held: bool,
    rings: [kit::Chosen<u8>; 2],
}
impl Default for Tray {
    fn default() -> Tray {
        Tray {
            tool: Tool::Pen(0),
            ink: 0,
            before: Tool::Pen(0),
            outer: None,
            wide: [1, 1],
            tone: Tone::Full,
            press: Press::default(),
            back: Default::default(),
            lift: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            strip: (0.0, 0.0),
            held: false,
            rings: Default::default(),
        }
    }
}
fn cell(i: usize) -> Rect {
    let gap = if i >= 4 { 6.0 } else { 0.0 };
    Rect::new(STRIP.x + 4.0 + i as f32 * CELL + gap, STRIP.y + 2.0, CELL, STRIP.h - 4.0)
}
impl Tray {
    /// What the present tool leaves on the leaf
    pub fn nib(&self) -> Nib {
        match self.tool {
            Tool::Eraser => Nib { ink: None, tone: Tone::Full, wide: RUBS[self.wide[1] as usize & 3] },
            _ => Nib { ink: Some(self.ink), tone: self.tone, wide: PENS[self.wide[0] as usize & 3] },
        }
    }
    pub fn take(&mut self, t: Tool) {
        if self.tool != t && self.tool != Tool::Eraser {
            self.before = self.tool;
        }
        if let Tool::Pen(i) = t {
            self.ink = i;
        }
        self.tool = t;
    }
    /// Thinner or wider
    pub fn wider(&mut self, up: bool) {
        let i = match self.tool {
            Tool::Pen(_) => 0,
            Tool::Eraser => 1,
            _ => return,
        };
        let w = &mut self.wide[i];
        *w = if up { (*w + 1).min(3) } else { w.saturating_sub(1) };
        self.strip.1 = 1.1;
    }
    /// The leaf has two other inks: the pen of the first of them is in the hand.
    pub fn fits(&mut self, free: [bool; 3]) {
        if !free[self.ink as usize % 3] {
            let i = free.iter().position(|f| *f).unwrap_or(0) as u8;
            self.ink = i;
            if let Tool::Pen(_) = self.tool {
                self.tool = Tool::Pen(i);
            }
            if let Tool::Pen(_) = self.before {
                self.before = Tool::Pen(i);
            }
        }
    }
    /// Which places the strip has for the present tool
    fn cells(&self) -> core::ops::Range<usize> {
        match self.tool {
            Tool::Pen(_) => 0..7,
            Tool::Eraser => 0..4,
            Tool::Bucket => 4..7,
            Tool::Scissors => 0..0,
        }
    }
    /// The sheet does not get the pen.
    pub fn has(&self, (x, y): (f32, f32)) -> bool {
        y >= TOOLS.y || self.strip.0 > 0.5 && STRIP.has(x, y)
    }
    /// `free`: the inks that the leaf can take. `can`: something can be drawn at all
    pub fn step(&mut self, m: &Moment, hand: &Hand, free: [bool; 3], can: bool) -> (Option<Order>, bool) {
        let mut order = None;
        let mut draw = self.back.step(m, hand);
        if core::mem::take(&mut self.back.back) {
            order = Some(Order::Back);
        }
        let f = &hand.finger;
        if f.phase == Phase::Down {
            self.held = self.strip.0 > 0.5 && STRIP.has(f.at.0, f.at.1);
            if !self.held && f.at.1 < TOOLS.y - HIGHER {
                self.strip.1 = 0.0;
            }
        }
        if self.held && f.is_down() {
            self.strip.1 = self.strip.1.max(0.8);
            if let Some(i) = self.cells().find(|&i| cell(i).has(f.at.0, f.at.1)) {
                let was = (self.wide, self.tone);
                match i {
                    0..4 => self.wide[(self.tool == Tool::Eraser) as usize] = i as u8,
                    _ => self.tone = TONES[i - 4],
                }
                if was != (self.wide, self.tone) {
                    order = Some(Order::Took);
                }
            }
        }
        let now = self.tool;
        let hit = |(x, y): (f32, f32)| {
            if NOTES.has(x, y) {
                return Some(Spot::Notes);
            }
            if self.outer.is_some() && TURN.inset(-3.0).has(x, y) {
                return Some(Spot::Turn);
            }
            if can && UNDO.has(x, y) {
                return Some(Spot::Undo);
            }
            if PLAY.inset(-3.0).has(x, y) {
                return Some(Spot::Play);
            }
            let i = ((x - TOOLS.x) / APART) as usize;
            let t = *TOOLSET.get(i).filter(|_| can && x >= TOOLS.x && x < NOTES.x)?;
            let there = !matches!(t, Tool::Pen(i) if !free[i as usize]);
            (there && y >= TOOLS.y - if t == now { HIGHER } else { 0.0 }).then_some(Spot::Tool(i as u8))
        };
        if !self.held {
            match self.press.step(f, hit) {
                Did::Long(Spot::Undo) => order = Some(Order::Redo),
                Did::Tap(Spot::Tool(i)) => {
                    let t = TOOLSET[i as usize % 6];
                    if t == self.tool {
                        self.strip.1 = if self.strip.1 > 0.0 { 0.0 } else { 4.0 };
                    } else {
                        self.strip.1 = 0.0;
                        self.take(t);
                    }
                    order = Some(Order::Took);
                }
                Did::Tap(Spot::Turn) => order = Some(Order::Turn),
                Did::Tap(Spot::Undo) => order = Some(Order::Undo),
                Did::Tap(Spot::Notes) => (order, self.strip.1) = (Some(Order::Notes), 0.0),
                Did::Tap(Spot::Play) => (order, self.strip.1) = (Some(Order::Play), 0.0),
                _ => {}
            }
        }
        draw |= self.press.moves(m.dt) || order.is_some();
        for (i, t) in TOOLSET.iter().enumerate() {
            let to = match t {
                _ if self.outer.is_some() => -2.3,
                _ if !can => -0.7,
                Tool::Pen(i) if !free[*i as usize] => -0.9,
                t if *t == self.tool => 1.0,
                _ => 0.0,
            };
            draw |= toward(&mut self.lift[i], to, m.dt, 0.12);
        }
        self.strip.1 = (self.strip.1 - m.dt).max(0.0);
        let out = (self.strip.1 > 0.0 && can && !self.cells().is_empty()) as u8 as f32;
        draw |= toward(&mut self.strip.0, out, m.dt, 0.12);
        self.rings[0].set(Some(self.wide[(self.tool == Tool::Eraser) as usize]));
        self.rings[1].set(Some(self.tone as u8));
        draw |= (self.rings[0].moves(m.dt) | self.rings[1].moves(m.dt)) && self.strip.0 > 0.0;
        (order, draw)
    }
    /// The notes lie over it, or a film runs: nothing is held any more.
    pub fn rests(&mut self, m: &Moment) -> bool {
        self.press.forget();
        self.strip.1 = 0.0;
        self.press.moves(m.dt) | toward(&mut self.strip.0, 0.0, m.dt, 0.12)
    }
    pub fn draw(&self, p: &mut kit::Pen, can_undo: bool, shows: Shows) {
        self.back.draw(p);
        // the front edge of the tray covers what has gone down into it
        p.l.clip(Some(Rect::new(0.0, 0.0, 320.0, 238.0)));
        for (i, &t) in TOOLSET.iter().enumerate() {
            let x = TOOLS.x + 1.0 + i as f32 * APART;
            let up = self.lift[i];
            let down = (self.press.held() == Some(Spot::Tool(i as u8))) as u8 as f32;
            let y = 206.0 + down - libm::roundf(HIGHER * if up > 0.0 { kit::ease(up) } else { up });
            let c = if up < 0.0 { Rgba::hex(0xA8A8A4) } else { Rgba::WHITE };
            let color = |i: u8| ink(i, false).mix(Rgba::hex(0x808080), (-up).clamp(0.0, 1.0) * 0.5);
            let (body, dye): (&Sprite, Option<(&Sprite, Rgba)>) = match t {
                Tool::Pen(i) => (&art::PEN, Some((&art::PEN_DYE, color(i)))),
                Tool::Bucket => (&art::BUCKET, Some((&art::BUCKET_DYE, color(self.ink)))),
                Tool::Eraser => (&art::ERASER, None),
                Tool::Scissors => (&art::SCISSORS, None),
            };
            p.l.sprite(body, x + 1.0, y + 1.0, Rgba([16, 12, 8, 90]), 0.0);
            p.l.sprite(body, x, y, c, 0.0);
            if let Some((d, c)) = dye {
                p.l.sprite(d, x, y, c, 0.0);
            }
        }
        p.l.clip(None);
        if let Some(outer) = self.outer {
            let name = if outer { p.tr("바깥쪽", "Outer") } else { p.tr("안쪽", "Inner") };
            kit::button(p, TURN, name, self.press.feel(Spot::Turn));
        }
        let down = |s| (self.press.held() == Some(s)) as u8 as f32;
        p.l.sprite(&art::NOTE, NOTES.x, NOTES.y + down(Spot::Notes), Rgba::WHITE, 0.0);
        let c = if can_undo { Rgba::WHITE } else { Rgba::WHITE.fade(0.55) };
        p.l.sprite(&art::UNDO, UNDO.x, 206.0 + down(Spot::Undo), c, 0.0);
        kit::button(p, PLAY, "", self.press.feel(Spot::Play));
        let y = PLAY.y + 14.0 + down(Spot::Play);
        let s = match shows {
            Shows::Play => &ft_view::art::cassette::PLAY,
            Shows::Pause => &ft_view::art::cassette::PAUSE,
            Shows::Shutter => &art::SPOT,
        };
        if shows == Shows::Shutter {
            p.l.stretch(s, Rect::new(PLAY.x + 14.0, y - 6.0, 12.0, 12.0), kit::RED, 0.0);
        } else {
            let (w, h) = s.size();
            p.l.sprite(s, libm::roundf(PLAY.x + 20.0 - w / 2.0), libm::roundf(y - h / 2.0), kit::INK, 0.0);
        }
        self.draw_strip(p);
    }
    fn draw_strip(&self, p: &mut kit::Pen) {
        if self.strip.0 <= 0.0 {
            return;
        }
        let cells = self.cells();
        let (from, to) = (cells.start, cells.end.max(cells.start + 1));
        let down = (1.0 - kit::ease(self.strip.0)) * 58.0;
        let at = Rect { x: cell(from).x - 4.0, w: cell(to - 1).x + CELL + 8.0 - cell(from).x, ..STRIP };
        p.l.clip(Some(Rect::new(0.0, 0.0, 320.0, 200.0)));
        kit::paper(p, at.moved(0.0, down), kit::Stock::White, kit::Ruling::Plain, 0.0);
        let color = if self.tool == Tool::Eraser { kit::FAINT.fade(0.5) } else { ink(self.ink, false) };
        for i in cells {
            let c = cell(i).moved(0.0, down);
            let (x, y) = c.middle();
            match i {
                0..4 => {
                    let w = if self.tool == Tool::Eraser { [3.0, 7.0, 12.0, 18.0][i] } else { PENS[i] as f32 };
                    let r = w / 2.0;
                    if w < 3.0 {
                        p.l.rect(Rect::new(x - 7.0, libm::floorf(y), 14.0, w), color, 0.0);
                    } else {
                        // a short line with round ends
                        p.l.rect(Rect::new(x - 7.0, y - r, 14.0, w), color, 0.0);
                        let s = &art::SPOT;
                        for (at, u) in [(x - 7.0 - r, 0.0), (x + 7.0, 32.0)] {
                            let half = Sprite { x: s.x + u as u16, w: 32, ..*s };
                            p.l.stretch(&half, Rect::new(at, y - r, r, w), color, 0.0);
                        }
                    }
                    kit::circle(p, c.inset(3.0), i as u32, self.rings[0].round(i as u8));
                }
                _ => {
                    let r = Rect::new(libm::floorf(x) - 11.0, libm::floorf(y) - 8.0, 22.0, 16.0);
                    match i {
                        4 => p.l.rect(r, color, 0.0),
                        5 => p.l.sprite(&own::HALF, r.x, r.y, color, 0.0),
                        _ => p.l.sprite(&own::LIGHT, r.x, r.y, color, 0.0),
                    }
                    kit::circle(p, c.inset(0.5), i as u32, self.rings[1].round(i as u8 - 4));
                }
            }
        }
        p.l.clip(None);
    }
}
