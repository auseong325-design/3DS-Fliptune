// SPDX-License-Identifier: GPL-3.0-only
//! The tray of drawing tools and the box of crayons, for every page that draws: which tool the hand has, how wide it draws and in
//! what colour. The tools stand in the tray, and the one that is used stands higher. What they do to the sheet is the business of
//! the page.
use super::canvas::{ink, rgb, Pen, Shape, PAINT};
use crate::{
    art::paint as art,
    kit::{self, toward, Hand, TOOLS},
};
use alloc::vec::Vec;
use ft_draw::{Font, Rect, Rgba, Sprite};
use ft_view::{input::Phase, Keys};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Tool {
    Pencil,
    Pen,
    Brush,
    Marker,
    Light,
    Crayon,
    Pastel,
    Chalk,
    Spray,
    Gel,
    Rainbow,
    Eraser,
    Bucket,
    Ruler,
    Stamp,
    Words,
    Scissors,
}
use Tool::*;
/// All of them as they stand in the tray of the drawing pad, those that are used most at its beginning
pub const ALL: &[Tool] = &[
    Pencil, Crayon, Eraser, Brush, Marker, Bucket, Pastel, Pen, Ruler, Words, Stamp, Scissors, Light, Chalk, Spray,
    Gel, Rainbow,
];
/// For pages with room for a drawing but not for more: a diary, a note
pub const FEW: &[Tool] =
    &[Pencil, Crayon, Eraser, Brush, Marker, Bucket, Pastel, Pen, Ruler, Stamp, Light, Chalk, Gel, Rainbow];
const COUNT: usize = 17;

struct Look {
    body: &'static Sprite,
    dye: Option<&'static Sprite>,
    ink: u8,
    /// Narrowest, widest, and at first
    wide: (u8, u8, u8),
}
impl Tool {
    fn look(self) -> Look {
        let l = |body, dye, ink, wide| Look { body, dye, ink, wide };
        match self {
            Pencil => l(&art::PENCIL, None, ink::PENCIL, (1, 8, 2)),
            Pen => l(&art::PEN, Some(&art::PEN_DYE), ink::PEN, (1, 16, 3)),
            Brush => l(&art::BRUSH, Some(&art::BRUSH_DYE), ink::BRUSH, (3, 32, 10)),
            Marker => l(&art::MARKER, Some(&art::MARKER_DYE), ink::MARKER, (4, 32, 12)),
            Light => l(&art::LIGHT, Some(&art::LIGHT_DYE), ink::LIGHT, (6, 36, 14)),
            Crayon => l(&art::CRAYON, Some(&art::CRAYON_DYE), ink::CRAYON, (3, 28, 7)),
            Pastel => l(&art::PASTEL, Some(&art::PASTEL_DYE), ink::PASTEL, (6, 48, 18)),
            Chalk => l(&art::CHALK, Some(&art::CHALK_DYE), ink::CHALK, (3, 32, 7)),
            Spray => l(&art::SPRAY, Some(&art::SPRAY_DYE), ink::SPRAY, (8, 48, 24)),
            Gel => l(&art::GEL, Some(&art::GEL_DYE), ink::GEL, (1, 10, 3)),
            Rainbow => l(&art::RAINBOW, None, ink::RAINBOW, (2, 28, 5)),
            Eraser => l(&art::ERASER, None, ink::ERASER, (2, 48, 14)),
            Bucket => l(&art::BUCKET, Some(&art::BUCKET_DYE), ink::PEN, (1, 1, 1)),
            Ruler => l(&art::RULER, None, ink::PEN, (1, 16, 3)),
            Stamp => l(&art::STAMP, None, ink::PEN, (1, 4, 1)),
            Words => l(&art::WORDS, None, ink::PEN, (1, 4, 1)),
            Scissors => l(&art::SCISSORS, None, ink::PEN, (1, 1, 1)),
        }
    }
    /// It leaves a line where the hand goes.
    pub fn draws(self) -> bool {
        (self as u8) <= Eraser as u8
    }
    /// Which tool has made what a trail tells of
    pub fn of(ink: u8) -> Tool {
        let found = ALL.iter().find(|t| t.draws() && t.look().ink == ink);
        match (found, ink) {
            (Some(&t), _) => t,
            (_, ink::FILL) => Bucket,
            (_, 0) => Pencil,
            (_, 2) => Brush,
            (_, 3) => Marker,
            (_, 4) => Light,
            (_, 5) => Crayon,
            (_, 6) => Chalk,
            (_, 8) => Gel,
            (_, 9) => Rainbow,
            _ => Pen,
        }
    }
    /// Its tip (or the middle of what it does) at a place, `high` points above what lies there, at a depth of the upper screen
    pub fn held(self, p: &mut kit::Pen, (x, y): (f32, f32), color: u16, angle: f32, high: f32, z: f32) {
        self.held_dark(p, (x, y), color, angle, high, z, Rgba([20, 20, 16, 70]));
    }
    /// It lies on paper and touches it: a narrow, dark shadow.
    pub fn lies(self, p: &mut kit::Pen, at: (f32, f32), color: u16, angle: f32) {
        self.held_dark(p, at, color, angle, 0.0, 0.0, Rgba([40, 26, 8, 135]));
    }
    #[allow(clippy::too_many_arguments)]
    fn held_dark(self, p: &mut kit::Pen, (x, y): (f32, f32), color: u16, angle: f32, high: f32, z: f32, dark: Rgba) {
        let l = self.look();
        let (sin, cos) = ft_draw::mat::sin_cos(angle);
        // the tip is above the middle of the picture
        let (x, y) = (x - 27.0 * sin, y + 27.0 * cos);
        let dark = dark.fade(1.0 - high * 0.04);
        p.l.turned(l.body, x + 2.0 + high * 0.6, y + 3.0 + high * 0.8, angle, 1.0, dark, z);
        p.l.turned(l.body, x, y, angle, 1.0, Rgba::WHITE, z);
        if let Some(d) = l.dye {
            p.l.turned(d, x, y, angle, 1.0, shown(color), z);
        }
    }
}
/// The type block for letters, with one that the hand knows
pub fn block(p: &kit::Pen) -> &'static Sprite {
    p.words.either([&art::WORDS, &art::WORDS_A])
}
/// How a tool leans in a right hand: from its tip it points away to the lower right.
pub const HELD: f32 = -0.62;
/// A colour of the sheet for the screen
pub fn shown(c: u16) -> Rgba {
    let part = |at: u16| {
        let v = (c >> at & 31) as u8;
        v << 3 | v >> 2
    };
    Rgba([part(0), part(5), part(10), 255])
}

/// The crayons in the box, the back row first
pub const CRAYONS: [u16; 24] = [
    rgb(0xF8, 0xF6, 0xF0),
    rgb(0xFB, 0xE9, 0x9A),
    rgb(0xF8, 0xCF, 0x32),
    rgb(0xF6, 0xA3, 0x2C),
    rgb(0xF8, 0xC9, 0xA6),
    rgb(0xF0, 0xA0, 0xB8),
    rgb(0xC6, 0xA6, 0xDC),
    rgb(0x98, 0xCC, 0xEE),
    rgb(0x7C, 0xD0, 0xBE),
    rgb(0xA8, 0xD0, 0x5C),
    rgb(0xC8, 0x94, 0x4E),
    rgb(0xA8, 0xA8, 0xA6),
    rgb(0x24, 0x24, 0x28),
    rgb(0xD8, 0x34, 0x2C),
    rgb(0xEE, 0x6C, 0x28),
    rgb(0xA0, 0x24, 0x44),
    rgb(0xDC, 0x50, 0x88),
    rgb(0x74, 0x48, 0xA0),
    rgb(0x2C, 0x3C, 0x84),
    rgb(0x28, 0x68, 0xC0),
    rgb(0x1C, 0x88, 0x94),
    rgb(0x2C, 0x90, 0x50),
    rgb(0x5C, 0x70, 0x2C),
    rgb(0x74, 0x44, 0x28),
];
pub const BLACK: u16 = CRAYONS[12];

/// What the hand has asked for in the tray
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    Undo,
    Redo,
    /// Nearer, and from the nearest back to all of it
    Zoom,
    /// The lens is carried over the view and is there now; true when it is put down.
    Look((f32, f32), bool),
    /// The dish is held over the sheet: it takes on the colour that is there.
    Dip((f32, f32)),
    /// The notes that belong to the page
    Notes,
    /// Another tool
    Took(Tool),
    /// The tool that it has already: what else can be chosen for it
    Again(Tool),
    /// Another colour or width
    Changed,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    Tool(usize),
    Notes,
    Dish,
    Undo,
    Lens,
}
/// Where the tools stand, and how far apart; what lies at the right of them
const ROOM: Rect = Rect::new(TOOLS.x, 200.0, 190.0, 40.0);
const APART: f32 = 28.0;
/// The pad of notes, for pages that have one: it takes the room of one tool.
pub const NOTES: Rect = Rect::new(196.0, 202.0, 30.0, 36.0);
const DISH: f32 = 226.0;
const UNDO: f32 = 256.0;
const LENS: f32 = 288.0;
/// Points that a tool stands higher when it is used
const HIGHER: f32 = 15.0;

pub struct Tools {
    list: &'static [Tool],
    pub tool: Tool,
    /// The one before the eraser, for going back to it
    before: Tool,
    wide: [u8; COUNT],
    pub color: u16,
    pub shape: Shape,
    pub mirror: bool,
    /// The sheet is made of single dots: pens without soft edges
    pub dots: bool,
    /// A pad of notes lies beside the tools: what the page can do besides, for a hand that only has the pen.
    notes: bool,
    /// It is in the hand: its place in the tray is empty.
    pub notes_out: bool,
    seed: u16,
    tray: kit::Tray,
    held: Option<Spot>,
    slides: bool,
    /// The lens or the dish has left the tray with the pen, which is there now.
    carried: Option<(f32, f32)>,
    /// The colour before the dish was carried away
    was: u16,
    long: bool,
    at: f32,
    from: f32,
    speed: f32,
    lift: [f32; COUNT],
    strip: Option<Strip>,
    pub crayons: Crayons,
    /// The way back into the drawer was touched.
    pub back: bool,
}
impl Tools {
    pub fn new(list: &'static [Tool]) -> Tools {
        let mut lift = [0.0; COUNT];
        lift[list[0] as usize] = 1.0;
        Tools {
            list,
            tool: list[0],
            before: list[0],
            wide: core::array::from_fn(|i| ALL.iter().find(|&&t| t as usize == i).map_or(1, |t| t.look().wide.2)),
            color: BLACK,
            shape: Shape::Line,
            mirror: false,
            dots: false,
            notes: false,
            notes_out: false,
            seed: 1,
            tray: Default::default(),
            held: None,
            slides: false,
            carried: None,
            was: BLACK,
            long: false,
            at: 0.0,
            from: 0.0,
            speed: 0.0,
            lift,
            strip: None,
            crayons: Crayons::default(),
            back: false,
        }
    }
    /// With a pad of notes beside the tools
    pub fn with_notes(self) -> Tools {
        Tools { notes: true, ..self }
    }
    /// The present tool as the sheet wants it. Every stroke gets a grain of its own.
    pub fn pen(&mut self) -> Pen {
        self.seed = self.seed.wrapping_mul(25173).wrapping_add(13849);
        let ink = match self.tool.look().ink {
            i if i >= ink::PENCIL && self.dots => ink::DOT,
            i => i,
        };
        Pen { ink, size: self.width(), mirror: self.mirror, color: self.color | PAINT, seed: self.seed }
    }
    pub fn width(&self) -> u8 {
        if self.dots {
            // a dot is large already
            return (self.wide[self.tool as usize] / 4).clamp(1, 8);
        }
        self.wide[self.tool as usize]
    }
    pub fn take(&mut self, t: Tool) {
        if self.tool != Eraser {
            self.before = self.tool;
        }
        self.tool = t;
        // it has to be seen
        if let Some(i) = self.list.iter().position(|&l| l == t) {
            let x = i as f32 * APART;
            self.at = self.at.clamp(x + APART - self.room().w, x).clamp(0.0, self.most());
        }
    }
    /// The eraser, and back to what was there before it
    pub fn turn_over(&mut self) {
        let to = if self.tool == Eraser { self.before } else { Eraser };
        self.take(to);
    }
    /// One step wider or thinner. The strip shows it for a moment.
    pub fn wider(&mut self, up: bool) -> bool {
        let (least, most, _) = self.tool.look().wide;
        if least == most {
            return false;
        }
        let n = &mut self.wide[self.tool as usize];
        let step = match *n {
            0..10 => 1,
            10..24 => 2,
            _ => 4,
        };
        *n = if up { *n + step } else { n.saturating_sub(step) }.clamp(least, most);
        self.show_width(1.1);
        true
    }
    /// The strip on which the width is chosen; it goes again by itself after so many seconds.
    pub fn show_width(&mut self, seconds: f32) {
        let up = self.strip.as_ref().map_or(0.0, |s| s.up);
        self.strip = Some(Strip { left: seconds, up, held: false });
    }
    pub fn hide(&mut self) {
        if let Some(s) = &mut self.strip {
            s.left = s.left.min(0.0);
        }
    }
    /// Something else comes over it.
    pub fn drop_strip(&mut self) {
        self.strip = None;
    }
    fn most(&self) -> f32 {
        (self.list.len() as f32 * APART - self.room().w).max(0.0)
    }
    fn room(&self) -> Rect {
        Rect { w: ROOM.w - if self.notes { APART } else { 0.0 }, ..ROOM }
    }
    /// The lens or the dish is in the hand.
    pub fn is_carried(&self) -> bool {
        self.carried.is_some()
    }
    /// The pen is on the tray, on the strip or on the box of crayons: the sheet does not get it.
    pub fn has(&self, at: (f32, f32)) -> bool {
        at.1 >= TOOLS.y
            || self.crayons.open
            || self.strip.as_ref().is_some_and(|s| s.up > 0.5 && STRIP.inset(-4.0).has(at.0, at.1))
    }
    /// True as the second answer when something has to be drawn again.
    pub fn step(&mut self, m: &ft_view::scene::Moment, hand: &Hand) -> (Option<Order>, bool) {
        if self.crayons.open || self.crayons.moves() {
            let (took, draw) = self.crayons.step(m.dt, hand, self.color);
            if let Some(c) = took {
                self.color = c;
            }
            return (took.map(|_| Order::Changed), draw);
        }
        let mut draw = self.tray.step(m, hand);
        self.back |= core::mem::take(&mut self.tray.back);
        let mut order = None;
        if let Some(s) = &mut self.strip {
            let (least, most, _) = self.tool.look().wide;
            let n = &mut self.wide[self.tool as usize];
            let was = *n;
            draw |= s.step(m.dt, hand, (least, most), n);
            if *n != was {
                order = Some(Order::Changed);
            }
            if s.up <= 0.0 && s.left <= 0.0 {
                self.strip = None;
            }
        }
        let f = &hand.finger;
        match f.phase {
            Phase::Down => {
                self.held = self.spot(f.at);
                (self.slides, self.long, self.from) = (false, false, self.at);
                (self.carried, self.was) = (None, self.color);
                draw |= self.held.is_some() || self.speed != 0.0;
                self.speed = 0.0;
            }
            Phase::Held => {
                if let Some(Spot::Tool(_)) = self.held {
                    self.slides |= (f.at.0 - f.from.0).abs() > 6.0;
                    if self.slides {
                        let to = (self.from + f.from.0 - f.at.0).clamp(-14.0, self.most() + 14.0);
                        draw |= to != self.at;
                        self.at = to;
                    }
                }
                if matches!(self.held, Some(Spot::Lens | Spot::Dish))
                    && (f.far > 10.0 || self.carried.is_some())
                    && self.carried != Some(f.at)
                {
                    self.hide();
                    self.carried = Some(f.at);
                    draw = true;
                    order = self.carry(f.at, false);
                }
                if self.held == Some(Spot::Undo) && !self.long && f.ms > kit::LONG {
                    // what was taken back too much
                    self.long = true;
                    order = Some(Order::Redo);
                }
            }
            Phase::Up => {
                let held = self.held.take();
                draw |= held.is_some();
                if self.slides {
                    self.speed = -f.speed().0.clamp(-900.0, 900.0);
                } else if self.carried.take().is_some() {
                    order = match held {
                        // back in the tray: nothing was meant
                        Some(Spot::Dish) if f.at.1 >= TOOLS.y => {
                            self.color = self.was;
                            Some(Order::Changed)
                        }
                        Some(Spot::Lens) if f.at.1 < TOOLS.y => Some(Order::Look(f.at, true)),
                        Some(Spot::Dish) => Some(Order::Changed),
                        _ => None,
                    };
                } else if held.is_some() && f.far < 14.0 && !self.long {
                    order = self.tapped(held);
                }
                self.slides = false;
            }
            Phase::None => (self.held, self.carried) = (None, None),
        }
        if self.held.is_none() {
            let was = self.at;
            self.at += self.speed * m.dt;
            self.speed *= 1.0 - (m.dt * 5.0).min(1.0);
            if self.speed.abs() < 8.0 {
                self.speed = 0.0;
            }
            let there = self.at.clamp(0.0, self.most());
            if there != self.at {
                self.speed = 0.0;
                self.at += (there - self.at) * (m.dt * 14.0).min(1.0);
                if (there - self.at).abs() < 0.4 {
                    self.at = there;
                }
            }
            draw |= was != self.at;
        }
        for &t in self.list {
            let to = (t == self.tool) as u8 as f32;
            draw |= toward(&mut self.lift[t as usize], to, m.dt, 0.12);
        }
        (order, draw)
    }
    /// What the lens or the dish does over the sheet
    fn carry(&self, at: (f32, f32), down: bool) -> Option<Order> {
        match self.held? {
            _ if at.1 >= TOOLS.y => None,
            Spot::Lens => Some(Order::Look(at, down)),
            _ => Some(Order::Dip(at)),
        }
    }
    fn spot(&self, (x, y): (f32, f32)) -> Option<Spot> {
        let room = self.room();
        if y < TOOLS.y || x < TOOLS.x {
            // the one that is used stands out of the tray
            let i = self.list.iter().position(|&t| t == self.tool)?;
            let at = self.place(i);
            return (y >= TOOLS.y - HIGHER && (at..at + APART).contains(&x) && (room.x..room.x + room.w).contains(&x))
                .then_some(Spot::Tool(i));
        }
        Some(match x {
            _ if x < room.x + room.w => {
                Spot::Tool((((x - room.x + self.at) / APART) as usize).min(self.list.len() - 1))
            }
            _ if self.notes && x < DISH - 1.0 => Spot::Notes,
            _ if x < UNDO - 1.0 => Spot::Dish,
            _ if x < LENS - 1.0 => Spot::Undo,
            _ => Spot::Lens,
        })
    }
    fn place(&self, i: usize) -> f32 {
        ROOM.x + i as f32 * APART - libm::roundf(self.at)
    }
    fn tapped(&mut self, held: Option<Spot>) -> Option<Order> {
        Some(match held? {
            Spot::Tool(i) => {
                let t = self.list[i];
                if t == self.tool {
                    return Some(Order::Again(t));
                }
                self.hide();
                self.take(t);
                Order::Took(t)
            }
            Spot::Dish => {
                self.hide();
                self.crayons.open(self.color);
                return None;
            }
            Spot::Notes => {
                self.hide();
                Order::Notes
            }
            Spot::Undo => Order::Undo,
            Spot::Lens => Order::Zoom,
        })
    }
    /// Over everything on the lower screen, `zoom`: how large the sheet is shown
    pub fn draw(&self, p: &mut kit::Pen, zoom: u32, can_undo: bool) {
        self.tray.draw(p);
        let room = self.room();
        p.l.clip(Some(Rect::new(room.x, 0.0, room.w, 240.0)));
        for (i, &t) in self.list.iter().enumerate() {
            let x = self.place(i) + 1.0;
            if x < room.x - APART || x > room.x + room.w {
                continue;
            }
            let down = !self.slides && self.held == Some(Spot::Tool(i));
            let y = 206.0 + down as u8 as f32 - libm::roundf(HIGHER * kit::ease(self.lift[t as usize]));
            let l = t.look();
            let body = if t == Words { block(p) } else { l.body };
            p.l.sprite(body, x + 1.0, y + 1.0, Rgba([16, 12, 8, 90]), 0.0);
            p.l.sprite(body, x, y, Rgba::WHITE, 0.0);
            if let Some(d) = l.dye {
                p.l.sprite(d, x + 1.0, y + 1.0, Rgba([16, 12, 8, 90]), 0.0);
                p.l.sprite(d, x, y, shown(self.color), 0.0);
            }
        }
        p.l.clip(None);
        let down = |s| (self.held == Some(s)) as u8 as f32;
        let c = Rgba::WHITE;
        if self.notes && !self.notes_out {
            p.l.sprite(&art::NOTE, NOTES.x, NOTES.y + down(Spot::Notes), c, 0.0);
        }
        let hand = |s| self.carried.filter(|_| self.held == Some(s));
        let dish = |p: &mut kit::Pen, x, y| {
            p.l.sprite(&art::DISH, x, y, c, 0.0);
            p.l.sprite(&art::DISH_DYE, x, y, shown(self.color), 0.0);
        };
        let lens = |p: &mut kit::Pen, x, y, n| {
            p.l.sprite(&art::LENS, x, y, c, 0.0);
            p.t.label(p.l, Font::Body, Rect::new(x + 4.0, y + 4.0, 23.0, 22.0), ft_draw::Align::Middle, kit::INK, n);
        };
        if hand(Spot::Dish).is_none() {
            dish(p, DISH, 204.0 + down(Spot::Dish));
        }
        let faint = if can_undo { c } else { c.fade(0.55) };
        p.l.sprite(&art::UNDO, UNDO, 206.0 + down(Spot::Undo), faint, 0.0);
        if hand(Spot::Lens).is_none() {
            let n = ["1", "2", "4", "8"][(zoom.max(1).ilog2() as usize).min(3)];
            lens(p, LENS, 202.0 + down(Spot::Lens), n);
        }
        if let Some(s) = &self.strip {
            s.draw(p, self);
        }
        // what is carried is above everything, and above the pen, so that the place under it is seen
        if let Some((x, y)) = hand(Spot::Dish) {
            let (x, y) = (libm::roundf(x - 16.0), libm::roundf(y - 38.0));
            kit::shadow(p, Rect::new(x + 3.0, y + 3.0, 26.0, 26.0), 7.0);
            dish(p, x, y);
        }
        if let Some((x, y)) = hand(Spot::Lens) {
            lens(p, libm::roundf(x - 15.0), libm::roundf(y - 15.0), "");
        }
        self.crayons.draw(p, self.color);
    }
    /// What is remembered of it between two times, and back again. Nothing of it can be wrong.
    pub fn keep(&self, out: &mut Vec<u8>) {
        out.extend([1, self.tool as u8, self.shape as u8]);
        out.extend(self.color.to_le_bytes());
        out.extend(self.wide);
        out.extend(self.crayons.wells.iter().flat_map(|w| w.to_le_bytes()));
        out.extend(self.crayons.worn);
    }
    /// What the page has written behind it comes back.
    pub fn remember<'a>(&mut self, kept: &'a [u8]) -> &'a str {
        let [1, tool, shape, a, b, rest @ ..] = kept else { return "" };
        let Some((wide, rest)) = rest.split_first_chunk::<COUNT>() else { return "" };
        let Some((wells, rest)) = rest.split_first_chunk::<16>() else { return "" };
        let Some((worn, rest)) = rest.split_first_chunk::<24>() else { return "" };
        self.color = u16::from_le_bytes([*a, *b]) | PAINT;
        for &t in ALL {
            let (least, most, _) = t.look().wide;
            self.wide[t as usize] = wide[t as usize].clamp(least, most);
            if t as u8 == *tool && self.list.contains(&t) && t.draws() {
                self.lift = [0.0; COUNT];
                self.lift[t as usize] = 1.0;
                self.take(t);
            }
        }
        self.shape = *Shape::ALL.get(*shape as usize).unwrap_or(&Shape::Line);
        for (w, b) in self.crayons.wells.iter_mut().zip(wells.as_chunks::<2>().0) {
            *w = u16::from_le_bytes(*b);
        }
        self.crayons.worn = worn.map(|w| w.min(WORN));
        core::str::from_utf8(rest).unwrap_or("")
    }
}

/// A strip of paper over the tray with a line that swells: how wide the tool draws
struct Strip {
    /// Seconds until it goes
    left: f32,
    up: f32,
    held: bool,
}
const STRIP: Rect = Rect::new(46.0, 152.0, 176.0, 34.0);
impl Strip {
    fn step(&mut self, dt: f32, hand: &Hand, (least, most): (u8, u8), n: &mut u8) -> bool {
        let f = &hand.finger;
        if f.phase == Phase::Down {
            self.held = self.up > 0.5 && STRIP.inset(-4.0).has(f.at.0, f.at.1);
            if !self.held && f.at.1 < TOOLS.y {
                self.left = 0.0;
            }
        }
        let was = *n;
        if self.held {
            let t = ((f.at.0 - STRIP.x - 16.0) / (STRIP.w - 40.0)).clamp(0.0, 1.0);
            *n = (least as f32 + (most - least) as f32 * t * t + 0.5) as u8;
            self.left = self.left.max(0.7);
            self.held = f.is_down();
        } else {
            self.left -= dt;
        }
        let to = (self.left > 0.0) as u8 as f32;
        toward(&mut self.up, to, dt, 0.12) || was != *n
    }
    fn draw(&self, p: &mut kit::Pen, t: &Tools) {
        let at = STRIP.moved(0.0, (1.0 - kit::ease(self.up)) * 62.0);
        // it comes out from behind the tray
        p.l.clip(Some(Rect::new(0.0, 0.0, 320.0, 200.0)));
        kit::paper(p, at, kit::Stock::White, kit::Ruling::Plain, 0.0);
        let (least, most, _) = t.tool.look().wide;
        let (x0, x1, y) = (at.x + 16.0, at.x + at.w - 24.0, at.y + at.h / 2.0);
        let line = Rgba([60, 56, 50, 60]);
        for i in 0..32 {
            let (a, b) = (i as f32 / 32.0, (i + 1) as f32 / 32.0);
            let half = |t: f32| (least as f32 + (most - least) as f32 * t * t).min(26.0) * 0.5;
            let at = |t: f32| x0 + (x1 - x0) * t;
            let (ra, rb) = (half(a), half(b));
            let to = [(at(a), y - ra), (at(b), y - rb), (at(a), y + ra), (at(b), y + rb)];
            // a point in the middle of the round spot
            let s = &art::SPOT;
            let uv = [(s.x as f32 + 32.0, s.y as f32 + 32.0); 4];
            p.l.quad(s.tex, ft_draw::Blend::Alpha, to, uv, [line; 4], [0.0; 4]);
        }
        let n = t.wide[t.tool as usize];
        let k = libm::sqrtf((n - least) as f32 / (most - least).max(1) as f32);
        let r = n.max(2) as f32 / 2.0;
        let c = if t.tool == Eraser { Rgba::hex(0xD8D4CA) } else { shown(t.color) };
        p.l.stretch(&art::SPOT, Rect::new(x0 + (x1 - x0) * k - r, y - r, 2.0 * r, 2.0 * r), c, 0.0);
        p.l.clip(None);
    }
}

/// How much shorter a crayon gets with use
const WORN: u8 = 16;
/// The box of crayons over the desk: two rows of twelve, and under it a white tray in which colours are mixed
#[derive(Default)]
pub struct Crayons {
    pub open: bool,
    up: f32,
    held: Option<Wax>,
    /// The pen has moved away with it.
    carried: bool,
    washed: bool,
    at: (f32, f32),
    cursor: Option<Wax>,
    lift: [f32; 24],
    /// Mixed colours; 0 is a clean hollow
    wells: [u16; 8],
    worn: [u8; 24],
    /// Points drawn with a crayon since it got shorter
    used: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wax {
    Crayon(usize),
    Well(usize),
}
const BOX: (f32, f32) = (8.0, 92.0);
const PANS: (f32, f32) = (12.0, 160.0);
impl Crayons {
    pub fn open(&mut self, color: u16) {
        self.open = true;
        self.cursor = None;
        self.held = None;
        self.find(color);
    }
    fn find(&self, color: u16) -> Option<Wax> {
        let same = |c: &u16| *c == color | PAINT;
        let crayon = CRAYONS.iter().position(same).map(Wax::Crayon);
        crayon.or_else(|| self.wells.iter().position(same).map(Wax::Well))
    }
    fn moves(&self) -> bool {
        self.up > 0.0
    }
    /// A line of so many points was drawn with this colour.
    pub fn wears(&mut self, color: u16, long: f32) {
        self.used += long;
        if self.used > 4000.0 {
            self.used = 0.0;
            if let Some(Wax::Crayon(i)) = self.find(color) {
                self.worn[i] = (self.worn[i] + 1) % (WORN + 1);
            }
        }
    }
    fn hit(&self, (x, y): (f32, f32)) -> Option<Wax> {
        if y >= PANS.1 - 2.0 {
            return Some(Wax::Well((((x - PANS.0 - 6.0) / 35.4) as usize).min(7)));
        }
        if y < 4.0 {
            return None;
        }
        let row = if y > 52.0 { 12 } else { 0 };
        let shift = if row == 0 { 4.0 } else { 0.0 };
        Some(Wax::Crayon(row + (((x - 12.0 - shift) / 24.6).max(0.0) as usize).min(11)))
    }
    fn color(&self, w: Wax) -> u16 {
        match w {
            Wax::Crayon(i) => CRAYONS[i],
            Wax::Well(i) => self.wells[i],
        }
    }
    /// A chosen colour, and whether it has to be drawn again
    fn step(&mut self, dt: f32, hand: &Hand, now: u16) -> (Option<u16>, bool) {
        let mut draw = toward(&mut self.up, self.open as u8 as f32, dt, 0.2);
        let f = &hand.finger;
        let mut took = None;
        if self.open && self.up > 0.6 {
            match f.phase {
                Phase::Down => {
                    (self.held, self.carried, self.washed) = (self.hit(f.at), false, false);
                    self.at = f.at;
                    self.cursor = None;
                    draw = true;
                }
                Phase::Held => {
                    self.carried |= f.far > 10.0 && self.held.is_some_and(|h| self.color(h) != 0);
                    if self.carried && self.at != f.at {
                        self.at = f.at;
                        draw = true;
                    }
                    if let (Some(Wax::Well(i)), false, false) = (self.held, self.carried, self.washed) {
                        // rubbed clean
                        if f.ms > kit::LONG && self.wells[i] != 0 {
                            (self.wells[i], self.washed, draw) = (0, true, true);
                        }
                    }
                }
                Phase::Up => {
                    draw = true;
                    let (held, over) = (self.held.take(), self.hit(f.at));
                    match (held, over) {
                        (Some(h), Some(Wax::Well(to))) if self.carried => {
                            if h != Wax::Well(to) {
                                self.mix_into(to, self.color(h));
                            }
                        }
                        (Some(h), _) if !self.carried && !self.washed => took = self.choose(h, now),
                        (None, None) => self.open = false,
                        _ => {}
                    }
                    self.carried = false;
                }
                Phase::None => {}
            }
            let k = hand.keys.down;
            let way = [(Keys::LEFT, -1i32, 0i32), (Keys::RIGHT, 1, 0), (Keys::UP, 0, -1), (Keys::DOWN, 0, 1)];
            for (key, dx, dy) in way {
                if (hand.keys.down.0 | hand.keys.again.0) & key.0 != 0 {
                    let was = self.cursor.or(self.find(now)).unwrap_or(Wax::Crayon(12));
                    self.cursor = Some(if self.cursor.is_none() { was } else { step(was, dx, dy) });
                    draw = true;
                }
            }
            if let (true, Some(c)) = (k.has(Keys::A), self.cursor) {
                took = self.choose(c, now);
            }
            if k.has(Keys::B) || k.has(Keys::X) {
                self.open = false;
            }
            self.open &= took.is_none();
        }
        let raised = self.held.filter(|_| !self.carried).or(self.cursor).or(self.find(now));
        for (i, l) in self.lift.iter_mut().enumerate() {
            draw |= toward(l, (raised == Some(Wax::Crayon(i))) as u8 as f32, dt, 0.1);
        }
        (took, draw)
    }
    /// A clean hollow gets some of the present colour.
    fn choose(&mut self, w: Wax, now: u16) -> Option<u16> {
        if let (Wax::Well(i), 0) = (w, self.color(w)) {
            self.wells[i] = now | PAINT;
            return None;
        }
        Some(self.color(w))
    }
    /// Colours are mixed like paint: yellow and blue give a green, not a grey.
    fn mix_into(&mut self, to: usize, c: u16) {
        let was = self.wells[to];
        self.wells[to] = if was == 0 { c } else { stir(was, c) };
    }
    fn draw(&self, p: &mut kit::Pen, now: u16) {
        if self.up <= 0.0 {
            return;
        }
        let t = kit::ease(self.up);
        p.l.rect(Rect::new(0.0, 0.0, 320.0, 240.0), Rgba([6, 14, 12, (92.0 * t) as u8]), 0.0);
        let down = libm::roundf((1.0 - t) * 236.0);
        // the inside of the box, then both rows, then its front
        let (bx, by) = (BOX.0, BOX.1 + down);
        kit::shadow(p, Rect::new(bx, by - 44.0, 304.0, 106.0), 6.0);
        p.l.shade(Rect::new(bx + 1.0, by - 46.0, 302.0, 50.0), Rgba::hex(0xB98B2E), Rgba::hex(0x5A4216), 0.0);
        for (i, &c) in CRAYONS.iter().enumerate() {
            let front = i >= 12;
            if self.carried && self.held == Some(Wax::Crayon(i)) {
                continue;
            }
            let x = 12.0 + (i % 12) as f32 * 24.6 + if front { 0.0 } else { 4.0 };
            let y = by + if front { -32.0 } else { -76.0 } + self.worn[i] as f32 - libm::roundf(9.0 * self.lift[i]);
            let high = (by + 4.0 - y).clamp(8.0, 76.0) as u16;
            let part = Sprite { h: high, ..art::FAT };
            p.l.sprite(&part, x + 1.5, y + 1.0, Rgba([24, 16, 6, 90]), 0.0);
            let light = if front { shown(c) } else { shown(c).mix(Rgba([70, 60, 40, 255]), 0.12) };
            p.l.sprite(&part, x, y, light, 0.0);
        }
        p.l.sprite(&art::BOX, bx, by, Rgba::WHITE, 0.0);
        // tr: printed on a box of crayons, in large letters
        let name = p.tr("크레용", "CRAYONS");
        p.write(Font::Title, (bx + 18.0, by + 13.0), 0.0, Rgba::hex(0x3A2418), name);
        let (px, py) = (PANS.0, PANS.1 + down);
        kit::shadow(p, Rect::new(px, py, 296.0, 38.0), 3.0);
        p.l.sprite(&art::PANS, px, py, Rgba::WHITE, 0.0);
        let chosen = self.cursor.or(self.find(now));
        for (i, &c) in self.wells.iter().enumerate() {
            let x = px + 10.0 + i as f32 * 35.4;
            if c != 0 {
                p.l.sprite(&art::PAN_DYE, x, py + 6.0, shown(c), 0.0);
            }
            if chosen == Some(Wax::Well(i)) {
                kit::circle(p, Rect::new(x, py + 5.0, 28.0, 28.0), i as u32, 1.0);
            }
        }
        if let (true, Some(h)) = (self.carried, self.held) {
            let (x, y) = self.at;
            // upside down in the hand: its tip goes into the hollow
            if let Wax::Crayon(_) = h {
                p.l.turned(&art::FAT, x + 13.0, y - 28.0, 3.5, 1.0, Rgba([20, 14, 6, 80]), 0.0);
                p.l.turned(&art::FAT, x + 11.0, y - 32.0, 3.5, 1.0, shown(self.color(h)), 0.0);
            } else {
                p.l.stretch(&art::PAN_DYE, Rect::new(x - 9.0, y - 18.0, 18.0, 17.0), shown(self.color(h)), 0.0);
            }
        }
    }
}
fn step(w: Wax, dx: i32, dy: i32) -> Wax {
    let (row, at) = match w {
        Wax::Crayon(i) => (i as i32 / 12, i as i32 % 12),
        Wax::Well(i) => (2, i as i32 * 3 / 2),
    };
    match (row + dy).clamp(0, 2) {
        2 if row == 2 => Wax::Well((at * 2 / 3 + (at % 3 != 0) as i32 + dx).clamp(0, 7) as usize),
        2 => Wax::Well((at * 2 / 3) as usize),
        r => Wax::Crayon((r * 12 + (at + dx).clamp(0, 11)) as usize),
    }
}
/// The middle of two colours as far as paint has one: each keeps back light, and what both keep back is gone.
fn stir(a: u16, b: u16) -> u16 {
    let part = |c: u16, at: u16| (c >> at & 31) as f32 / 31.0;
    let mut out = PAINT;
    for at in [0, 5, 10] {
        let (x, y) = (part(a, at), part(b, at));
        // between the mean of lamps and the mean of filters
        let v = 0.45 * (x + y) * 0.5 + 0.55 * libm::sqrtf(x * y);
        out |= ((v * 31.0 + 0.5) as u16).min(31) << at;
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_remembers_and_does_not_trip() {
        let mut t = Tools::new(ALL);
        t.take(Marker);
        t.wider(true);
        t.color = CRAYONS[5];
        t.crayons.wells[3] = stir(CRAYONS[2], CRAYONS[19]);
        let mut kept = Vec::new();
        t.keep(&mut kept);
        let mut again = Tools::new(ALL);
        again.remember(&kept);
        assert_eq!(
            (again.tool, again.color, again.wide, again.crayons.wells),
            (Marker, t.color, t.wide, t.crayons.wells)
        );
        for n in 0..kept.len() {
            Tools::new(FEW).remember(&kept[..n]);
        }
        Tools::new(FEW).remember(&[1; 200].map(|b| b * 255));
        // yellow and blue
        let g = t.crayons.wells[3];
        assert!(g >> 5 & 31 > g & 31 && g >> 5 & 31 >= g >> 10 & 31, "{g:x}");
    }
    /// Everything in the tray with the pen alone, and nothing twice
    #[test]
    fn a_pen_is_enough() {
        use alloc::vec;
        use ft_view::{demo::Demo, scene::Moment, Input};
        let demo = Demo::new();
        let mut hand = Hand::default();
        let mut ms = 0;
        let mut go = |t: &mut Tools, way: &[(f32, f32)]| {
            let mut out = vec![];
            for touch in way.iter().flat_map(|&p| [Some(p); 3]).chain([None; 3]) {
                ms += 16;
                let i = Input { now: ms, dt: 16, touch, ..Default::default() };
                let m = Moment { model: &demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
                hand.step(&i);
                out.extend(t.step(&m, &hand).0);
            }
            out
        };
        let mut t = Tools::new(ALL);
        // without the pad its place belongs to the tools
        assert!(matches!(go(&mut t, &[(208.0, 220.0)])[..], [Order::Took(_)]));
        t = t.with_notes();
        t.take(Pencil);
        assert_eq!(go(&mut t, &[(208.0, 220.0)]), [Order::Notes]);
        assert_eq!(go(&mut t, &[(300.0, 220.0), (301.0, 221.0)]), [Order::Zoom]);
        // the lens is carried over the sheet and put down
        let way = [(300.0, 220.0), (280.0, 190.0), (160.0, 100.0), (161.0, 100.0)];
        let all = go(&mut t, &way);
        assert_eq!(all.last(), Some(&Order::Look((161.0, 100.0), true)));
        assert!(all[..all.len() - 1].iter().all(|o| matches!(o, Order::Look(_, false))), "{all:?}");
        // and back into the tray: nothing
        let way = [(300.0, 220.0), (280.0, 190.0), (290.0, 220.0)];
        assert!(go(&mut t, &way).iter().all(|o| matches!(o, Order::Look(_, false))));
        // the dish
        t.color = CRAYONS[3];
        let all = go(&mut t, &[(240.0, 220.0), (200.0, 120.0)]);
        assert_eq!(all, [Order::Dip((200.0, 120.0)), Order::Changed]);
        go(&mut t, &[(240.0, 220.0), (200.0, 120.0), (240.0, 221.0)]);
        assert!(!t.crayons.open && !t.is_carried());
        go(&mut t, &[(240.0, 220.0)]);
        assert!(t.crayons.open);
    }
    #[test]
    fn every_tool_has_its_own_ink() {
        for &t in ALL.iter().filter(|t| t.draws()) {
            assert_eq!(Tool::of(t.look().ink), t);
        }
    }
}
