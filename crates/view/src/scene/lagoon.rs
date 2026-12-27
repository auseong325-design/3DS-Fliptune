// SPDX-License-Identifier: MIT
//! Lagoon CD: a disc in clear water, gel buttons, jewel cases, light from above. The look of 2001 to 2007.
mod above;
mod page;
pub mod pool;
mod rows;
#[cfg(test)]
mod tests;
mod tone;

use super::{crates::Dress, Scene};
use crate::{
    art::{self, lagoon as a, lagoon_snd as snd},
    build::join,
    model::{Now, Row, Status},
    skin::{Feel, KeyKind, Page, Pen, Places, Push, Sign, Theme, Touch},
};
use core::ops::Range;
use ft_draw::{Rect, Rgba};
pub use pool::Pool;

/// The rows lie a little over the spines, because water and cases do.
const PLACES: Places = Places {
    rows: [Rect::new(24.0, 56.0, 266.0, 144.0), Rect::new(24.0, 55.0, 266.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(212.0, 2.0, 46.0, 19.0), Rect::new(212.0, 4.0, 46.0, 19.0)],
    letters: Rect::new(292.0, 31.0, 20.0, 166.0),
    all: Rect::new(186.0, 31.0, 48.0, 20.0),
    mix: Rect::new(237.0, 31.0, 48.0, 20.0),
};
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 98.0,
    crate_mesh: a::BOX,
    crate_tex: a::PLASTIC,
    crate_glass: true,
    edge: Rgba::hex(0xF4FAFC),
    shadow: a::SPOT,
    label: a::LABEL,
    tag: a::TAG,
    ink: ink::INK,
    note: ink::SOFT,
    rule: ink::RULE,
};

/// The theme.
#[derive(Default)]
pub struct Lagoon {
    pool: Pool,
}
impl Theme for Lagoon {
    fn name(&self) -> [&'static str; 2] {
        ["라군 CD", "Lagoon CD"]
    }
    fn group(&self) -> u16 {
        art::LAGOON
    }
    fn places(&self) -> &Places {
        &PLACES
    }
    fn scene(&mut self) -> &mut dyn Scene {
        &mut self.pool
    }
    fn dress(&self) -> &Dress {
        &DRESS
    }
    fn ground(&mut self, p: &mut Pen, page: Page) {
        page::ground(p, page);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        page::tabs(p, names, now, feel);
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        page::track(p, now, grab, star);
    }
    fn transport(&mut self, p: &mut Pen, middle: Sign, feel: [Feel; 3]) {
        page::transport(p, middle, feel);
    }
    fn small(&mut self, p: &mut Pen, at: Rect, name: &str, value: Option<&str>, feel: Feel) {
        page::small(p, at, name, value, feel);
    }
    fn button(&mut self, p: &mut Pen, at: Rect, name: &str, feel: Feel) {
        page::button(p, at, name, feel);
    }
    fn head(&mut self, p: &mut Pen, name: &str, note: &str, buttons: Option<[Feel; 2]>) {
        let strip = page::strip(p);
        page::head(p, name, note, buttons, [PLACES.all, PLACES.mix], strip);
    }
    fn row(&mut self, p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
        rows::row(p, at, row, feel, push);
    }
    fn letters(&mut self, p: &mut Pen, letters: &[&str], now: Option<usize>, feel: Feel) {
        page::letters(p, PLACES.letters, letters, now, feel);
    }
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32) {
        page::bubble(p, y, letter, t);
    }
    fn scroll(&mut self, p: &mut Pen, at: Rect, from: f32, to: f32) {
        page::scroll(p, at, from, to);
    }
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str) {
        page::empty(p, text, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        page::mini(p, now, feel);
    }
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        page::line(p, at, text, feel);
    }
    fn key(&mut self, p: &mut Pen, at: Rect, name: &str, kind: KeyKind, feel: Feel) {
        page::key(p, at, name, kind, feel);
    }
    fn typed(&mut self, p: &mut Pen, text: &str, open: bool, blink: bool) {
        page::typed(p, text, open, blink);
    }
    fn answers(
        &mut self,
        p: &mut Pen,
        rows: &[(Row, Option<Range<usize>>)],
        first: u32,
        total: u32,
        chosen: Option<u32>,
    ) {
        above::answers(p, &mut self.pool, rows, first, total, chosen);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        page::sheet(p, at, from, t);
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, name: &str, feel: Feel) {
        let from = p.list.cmds.len();
        page::choice(p, at, name, feel);
        join(p.list, from);
    }
    fn parts(&mut self, p: &mut Pen, at: &[Rect; 4], names: &[&str; 4], feel: &[Feel; 4]) {
        page::parts(p, at, names, feel);
    }
    fn setting(&mut self, p: &mut Pen, at: Rect, name: &str, values: &[&str], now: usize, feel: &[Feel]) {
        let from = p.list.cmds.len();
        page::setting(p, at, name, values, now, feel);
        join(p.list, from);
    }
    fn fact(&mut self, p: &mut Pen, at: Rect, name: &str, value: &str) {
        page::fact(p, at, name, value);
    }
    fn note(&mut self, p: &mut Pen, text: &str, t: f32) {
        page::note(p, text, t);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        above::status(p, s);
    }
    fn sings(&mut self, on: bool) {
        self.pool.words = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        above::lyrics(p, lines, t);
    }
    fn equalizer(
        &mut self,
        p: &mut Pen,
        at: &[Rect; 10],
        gains: &[i8; 10],
        names: &[&str; 10],
        feel: &[Feel; 10],
        on: bool,
    ) {
        tone::equalizer(p, at, gains, names, feel, on);
    }
    fn spectrum(
        &mut self,
        p: &mut Pen,
        at: Rect,
        left: &[u8],
        right: &[u8],
        bands: &[u8; 24],
        peaks: &[u8; 24],
        levels: [u8; 2],
    ) {
        tone::spectrum(p, &self.pool, at, [left, right], bands, peaks, levels);
    }
    fn sound(&self, s: Touch) -> Option<u16> {
        Some(match s {
            Touch::Tab => snd::TAB,
            Touch::Row => snd::ROW,
            Touch::Open => snd::OPEN,
            Touch::Close => snd::CLOSE,
            Touch::Press => snd::PRESS,
            Touch::Release => snd::RELEASE,
            Touch::On => snd::ON,
            Touch::Off => snd::OFF,
            Touch::Push => snd::PUSH,
            Touch::Unpush => snd::UNPUSH,
            Touch::Key => snd::KEY,
            Touch::Star => snd::STAR,
            Touch::Flip => snd::FLIP,
            Touch::Stop => snd::STOP,
        })
    }
}

/// Colours. Shadows are deep water, never black.
pub mod ink {
    use ft_draw::Rgba;
    pub const INK: Rgba = Rgba::hex(0x0E4E6E);
    pub const SOFT: Rgba = Rgba::hex(0x247A9C);
    pub const FAINT: Rgba = Rgba::hex(0x5A9DB8);
    /// Tint of white things under a finger
    pub const PRESSED: Rgba = Rgba::hex(0xC2DCE6);
    /// Printed lines on white paper
    pub const RULE: Rgba = Rgba::hex(0xBFDCE6);
    pub const LINE: Rgba = Rgba::hex(0x1C9CC8);
    /// Tint of the white signs on gel without colour
    pub const DRY: Rgba = Rgba::hex(0x8FB2C0);
    /// Under white letters on water
    pub const UNDER: Rgba = Rgba::hex(0x0A5078);
    pub const GOLD: Rgba = Rgba::hex(0xF08A1C);
    // water by its depth, and what the disc keeps from it
    pub const SHALLOW: Rgba = Rgba::hex(0xD2FBFF);
    pub const MIDDLE: Rgba = Rgba::hex(0x8CE4F6);
    pub const DEEP: Rgba = Rgba::hex(0x58BEE6);
    pub const SHADE: Rgba = Rgba::hex(0x145E94);
    pub const NET: Rgba = Rgba::hex(0x6E9EA8);
    pub const SILVER: Rgba = Rgba::hex(0xFFFFFF);
    pub const SILVER_DARK: Rgba = Rgba::hex(0x9FB6CC);
}

/// A sine without a table: `t` in turns. Off by 6 percent of its height at most, and as smooth.
pub fn wave(t: f32) -> f32 {
    let f = t - (t as i32) as f32;
    let f = if f < 0.0 { f + 1.0 } else { f } - 0.5;
    let y = 8.0 * f * (2.0 * f.abs() - 1.0);
    y * (0.775 + 0.225 * y.abs())
}
