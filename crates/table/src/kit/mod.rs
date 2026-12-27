// SPDX-License-Identifier: GPL-3.0-only
//! The stationery of the desk: everything that the pages have in common, bought in one shop by one person. Buttons are erasers,
//! keys are the rubber keys of an organiser, headings are name labels, a choice of things is a note in a clip. The light comes
//! from the upper left everywhere.
//!
//! A page makes a `Pen` for each screen and hands it to the functions here. What is touched is asked of a `Press`, which gives
//! back the thing that was let go and a `Feel` for every thing that is drawn. Pages draw no buttons, frames or shadows of their
//! own.
use crate::art::table as art;
use alloc::{borrow::Cow, string::String, vec::Vec};
use ft_draw::{Align, Blend, Font, List, Nine, Rect, Rgba, Sprite, Type};
use ft_text::tongue::{Script, Tongue};
use ft_view::{
    model::Setting,
    scene::Moment,
    words::{Pair, Words},
};

mod bar;
mod board;
mod edit;
mod marks;
mod paper;
mod sheet;
mod sound;
mod touch;
mod writing;

pub use bar::{Bar, Tray, TOOLS, WORK};
pub use board::{Board, Kind as BoardKind};
pub use edit::{Cells, Editor, Layout, Way, BOX, LIMIT};
pub use ft_view::{
    build::fit,
    input::{Finger, Hand, Keys, LONG},
    kit::{ease, toward},
    skin::Feel,
};
pub use marks::{circle, circle_with, corners, date_stamp, stroke, tape, STAMPED};
pub use paper::{askew, paper, shadow, sheet_of, Ruling, Stock, SHADE};
pub use sheet::{Choice, Picked, Sheet};
pub use sound::{Noise, Sound};
pub use touch::{Chosen, Did, Press, ROUND};
pub use writing::{tick_box, Writing};

/// For `Toy::also`: what the stationery and the bar are drawn from
pub const ALSO: &[u16] = &[crate::art::TABLE, ft_view::art::CASSETTE];

/// Colours that are printed or written on things
pub const INK: Rgba = Rgba::hex(0x33302B);
/// Fainter print: dates, numbers, notes
pub const FAINT: Rgba = Rgba::hex(0x8A8272);
pub const RED: Rgba = Rgba::hex(0xBE3A2C);
pub const BLUE: Rgba = Rgba::hex(0x2B4A86);
/// A soft pencil
pub const PENCIL: Rgba = Rgba::hex(0x5A5650);
/// What a calendar prints a day of the week in: red the day of rest, blue the one beside it, `other` the rest
pub fn day_ink(t: &Tongue, day: u8, other: Rgba) -> Rgba {
    let [red, blue] = t.rest();
    match day {
        d if d == red => RED,
        d if d == blue => BLUE,
        _ => other,
    }
}

/// What a page draws with
pub struct Pen<'a> {
    pub l: &'a mut List,
    pub t: &'a mut Type,
    pub m: &'a Moment<'a>,
    pub words: &'static Words,
    /// Large letters were chosen in the settings.
    pub large: bool,
    /// Buttons for the left hand
    pub left: bool,
}
impl<'a> Pen<'a> {
    pub fn new(m: &'a Moment<'a>, l: &'a mut List, t: &'a mut Type) -> Pen<'a> {
        let set = |s| m.model.setting(s);
        let (large, left) = (set(Setting::Letters) == 1, set(Setting::LeftHand) == 1);
        Pen { l, t, m, words: m.model.words(), large, left }
    }
    /// A word in the language of the screens
    pub fn tr(&self, korean: &'static str, english: &'static str) -> &'static str {
        self.words.tr(korean, english)
    }
    pub fn say(&self, p: Pair) -> &'static str {
        self.words.say(p)
    }
    /// Rows and lists of the page run from right to left.
    pub fn from_right(&self) -> bool {
        self.words.tongue.from_right()
    }
    /// For what is drawn here left and right change places when the words are read from the right: in a field whose left and right
    /// edge add up to `sum`. Everything is said as in the other languages. Not for scenes; where a finger hits something is
    /// for the page to turn as well.
    pub fn turned<R>(&mut self, sum: f32, draw: impl FnOnce(&mut Self) -> R) -> R {
        if !self.from_right() {
            return draw(self);
        }
        self.turn(sum);
        let r = draw(self);
        self.turn_back();
        r
    }
    /// The same from here to `turn_back`
    pub fn turn(&mut self, sum: f32) {
        if self.from_right() {
            self.l.turn(Some(sum));
            self.t.turned = true;
        }
    }
    pub fn turn_back(&mut self) {
        self.l.turn(None);
        self.t.turned = false;
    }
    /// Letters for names and texts, as large as the settings say
    pub fn font(&self) -> Font {
        if self.large {
            Font::Title
        } else {
            Font::Body
        }
    }
    /// One line on something that lies askew: begins at `(x, y)`, the top of the line, and goes on in the direction of `angle`
    /// (radians, clockwise).
    pub fn write(&mut self, f: Font, (x, y): (f32, f32), angle: f32, c: Rgba, s: &str) {
        self.write_large(f, (x, y), angle, 1.0, c, s);
    }
    /// One line of handwriting in a certain `room`: smaller when it is long, at last without its end. The feet of the letters
    /// stand where they would without that.
    pub fn hand(&mut self, at: (f32, f32), angle: f32, room: f32, c: Rgba, s: &str) {
        self.hand_to(1.0, at, angle, room, c, s);
    }
    /// The same on a label or a card that stays as it is when the page is turned: what is read from the right begins at the right
    /// end of its `room`.
    pub fn hand_on(&mut self, at: (f32, f32), angle: f32, room: f32, c: Rgba, s: &str) {
        self.hand_on_to(1.0, at, angle, room, c, s);
    }
    pub fn hand_on_to(&mut self, most: f32, (x, y): (f32, f32), angle: f32, room: f32, c: Rgba, s: &str) {
        let mut along = 0.0;
        if self.from_right() || ft_text::turn::from_right(s) {
            let wide = self.t.width(Font::Pen, s).max(1) as f32;
            along = (room - wide * (room / wide).clamp(0.6, most)).max(0.0);
        }
        let (sin, cos) = ft_draw::mat::sin_cos(angle);
        self.hand_to(most, (x + along * cos, y + along * sin), angle, room, c, s);
    }
    /// How large something is written that is there to be read, like the rows of a list: `most` for `hand_to`
    pub fn size(&self) -> f32 {
        if self.large {
            1.25
        } else {
            1.0
        }
    }
    /// The same with letters `most` times as large where there is room
    pub fn hand_to(&mut self, most: f32, (x, y): (f32, f32), angle: f32, room: f32, c: Rgba, s: &str) {
        let size = (room / self.t.width(Font::Pen, s).max(1) as f32).clamp(0.6, most);
        // half a point more, or a name that was made to fit exactly loses its last letter to the rounding
        let s = fitting(self.t, Font::Pen, s, room / size + 0.5);
        let down = (1.0 - size) * self.t.line(Font::Pen).1 as f32;
        let (sin, cos) = ft_draw::mat::sin_cos(angle);
        self.write_large(Font::Pen, (x - down * sin, y + down * cos), angle, size, c, &s);
    }
    /// The same with letters `size` times as large. For `Font::Pen`, 0.6 to 1.6; pixel fonts look torn.
    pub fn write_large(&mut self, f: Font, (x, y): (f32, f32), angle: f32, size: f32, c: Rgba, s: &str) {
        if angle == 0.0 && size == 1.0 {
            self.t.draw(self.l, f, x, y, c, s);
            return;
        }
        let (sin, cos) = ft_draw::mat::sin_cos(angle);
        self.t.draw_on(self.l, f, c, s, &|a, b| {
            let (a, b) = (a * size, b * size);
            (x + a * cos - b * sin, y + a * sin + b * cos, 0.0)
        });
    }
}
/// Where a line of handwriting begins that stands in the middle of a row `h` high, in the size of `Pen::size`
pub fn line_in(p: &Pen, y: f32, h: f32) -> f32 {
    p.t.centre(Font::Pen, Rect::new(0.0, y, 1.0, h)).y + libm::roundf((p.size() - 1.0) * 6.0)
}
/// The keyboards begin with the letters of Korean.
pub fn hangul(m: &Moment) -> bool {
    m.model.words().tongue.script == Script::Hangul
}
/// The language of the screens: its place in `ft_text::tongue::ALL`
pub fn tongue(m: &Moment) -> usize {
    ft_view::screens::Screens::tongue(m.model)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
}
/// The cutting mat, the whole screen. Both together are one desk: the lines go on from one screen to the other, and it gets a
/// little darker away from the lamp.
pub fn mat(p: &mut Pen, side: Side) {
    // wider than the upper screen, because it lies a little behind the glass
    let (x, y, w, z) = if side == Side::Top { (-8.0, 0.0, 416.0, DEEP) } else { (0.0, 240.0, 320.0, 0.0) };
    // three inches further to the right below: the same cuts do not come twice
    let from = if side == Side::Top { x } else { x + 40.0 + 192.0 };
    let (at, uv) = (Rect::new(x, 0.0, w, 240.0), Rect::new(from, y, w, 240.0));
    let light = |y: f32| {
        [Rgba::WHITE.mix(Rgba::hex(0xB9C4C6), y / 480.0), Rgba::WHITE.mix(Rgba::hex(0xB9C4C6), y / 480.0 + 0.4)]
    };
    let ([a, b], [c, d]) = (light(y), light(y + 240.0));
    p.l.quad(art::MAT, Blend::Solid, corners_of(at), corners_of(uv), [a, b, c, d], [z; 4]);
    if side == Side::Top {
        // the inches are printed so near the edge that no sheet covers them: a single one that peeps out would look like a
        // number of the sheet
        for (i, s) in ["8", "7", "6", "5"].into_iter().enumerate() {
            let y = 25.0 + 64.0 * i as f32;
            p.t.draw_on(p.l, Font::Small, PRINTED, s, &|a, b| (7.0 + a, y + b, z));
        }
    }
}
/// The lines and numbers of the mat
const PRINTED: Rgba = Rgba([150, 208, 186, 150]);
/// The corners of a rectangle as `List::quad` wants them
fn corners_of(r: Rect) -> [(f32, f32); 4] {
    [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)]
}
/// How far the desk lies behind the glass of the upper screen. Things on it lie between that and 0.
pub const DEEP: f32 = 4.0;

/// Widths of the erasers, and their height
pub const WIDE: [f32; 4] = [48.0, 64.0, 88.0, 120.0];
pub const HIGH: f32 = 28.0;
const RUBBERS: [[&Sprite; 4]; 2] = [
    [&art::RUBBER48, &art::RUBBER64, &art::RUBBER88, &art::RUBBER120],
    [&art::RUBBER48_DOWN, &art::RUBBER64_DOWN, &art::RUBBER88_DOWN, &art::RUBBER120_DOWN],
];
/// Under a finger there is less light.
const SQUEEZED: Rgba = Rgba::hex(0xE8E7E2);
/// The smallest eraser that has room for a name
pub fn width(t: &Type, name: &str) -> f32 {
    let w = t.width(Font::Body, name) as f32 + 24.0;
    WIDE.into_iter().find(|&b| b >= w).unwrap_or(WIDE[3])
}
/// Erasers side by side from `x` on, each as wide as its name needs. Where they lie, for `Press` and for `button`
pub fn row(t: &Type, x: f32, y: f32, names: &[&str]) -> Vec<Rect> {
    let mut x = x;
    let mut each = |n: &&str| {
        let w = width(t, n);
        x += w + 4.0;
        Rect::new(x - w - 4.0, y, w, HIGH)
    };
    names.iter().map(&mut each).collect()
}
/// How wide the erasers are that share `room`: as wide as is wished for each when its name has room there, else as wide as the
/// name needs. When they have no room together, long words get the next smaller eraser and small letters: first the one that
/// loses least of its name.
pub fn shares(t: &Type, names: &[(&str, f32)], room: f32) -> Vec<f32> {
    let wish = |&(n, w): &(&str, f32)| if t.width(Font::Body, n) as f32 + 18.0 <= w { w } else { width(t, n) };
    let mut wide: Vec<f32> = names.iter().map(wish).collect();
    let less = |w: f32| WIDE.into_iter().rev().find(|&b| b < w);
    while wide.iter().sum::<f32>() > room {
        let lost = |i: usize| {
            less(wide[i]).map_or(f32::MAX, |b| (t.width(Font::Small, names[i].0) as f32 + 18.0 - b).max(0.0))
        };
        let first = |&a: &usize, &b: &usize| lost(a).total_cmp(&lost(b)).then(wide[b].total_cmp(&wide[a]));
        let i = (0..wide.len()).min_by(first).unwrap_or(0);
        let Some(b) = less(wide[i]) else { break };
        wide[i] = b;
    }
    wide
}
/// Erasers beside each other in the middle of `at`: how wide with [`shares`], six points apart, or two when the words are long
pub fn beside(t: &Type, at: Rect, names: &[(&str, f32)]) -> Vec<Rect> {
    let between = names.len().saturating_sub(1) as f32;
    let wide = shares(t, names, at.w - 2.0 * between);
    let all: f32 = wide.iter().sum();
    let gap = libm::floorf(((at.w - all) / between.max(1.0)).clamp(0.0, 6.0));
    let mut x = at.x + libm::floorf((at.w - all - gap * between) / 2.0);
    let mut each = |w: f32| {
        x += w + gap;
        Rect::new(x - w - gap, at.y, w, at.h)
    };
    wide.into_iter().map(&mut each).collect()
}
/// A button: a white rubber in its paper sleeve with a name printed on it. It lies in the middle of `at`, as wide as the widest of
/// `WIDE` that has room there.
pub fn button(p: &mut Pen, at: Rect, name: &str, feel: Feel) {
    button_with(p, at, name, feel, feel.on as u8 as f32);
}
/// The same for one of several that belong together: `round`: how much of its circle is drawn, from `Chosen::round`
pub fn button_with(p: &mut Pen, at: Rect, name: &str, feel: Feel, round: f32) {
    let i = WIDE.iter().rposition(|&w| w <= at.w).unwrap_or(0);
    let picture = RUBBERS[feel.down as usize][i];
    let (w, h) = picture.size();
    let (mx, my) = at.middle();
    let (x, y) = (libm::roundf(mx - w / 2.0), libm::roundf(my - h / 2.0));
    shadow(p, Rect::new(x, y, w, h), if feel.down { 1.5 } else { 3.0 });
    p.l.sprite(picture, x, y, if feel.down { SQUEEZED } else { Rgba::WHITE }, 0.0);
    let ink = if feel.off { FAINT.fade(0.6) } else { INK };
    // on the paper sleeve; the rubber looks out at the right
    let at = Rect::new(mx - WIDE[i] / 2.0, at.y, WIDE[i], at.h);
    let sleeve = Rect::new(at.x + 5.0, at.y + feel.down as u8 as f32, at.w - 18.0, at.h);
    // a language with long words gets small letters
    let f = fit(p.t, &[Font::Body, Font::Small], sleeve.w, name);
    p.t.label(p.l, f, sleeve, Align::Middle, ink, name);
    if round > 0.0 {
        // the pencil stays on the paper sleeve
        let w = (p.t.width(f, name) as f32 + 12.0).min(at.w - 16.0);
        let around = Rect::new(sleeve.middle().0 - w / 2.0, at.y + 5.0, w, at.h - 10.0);
        circle(p, around, i as u32 + name.len() as u32, round);
    }
}
/// The eraser that gives a line a box (`Editor::give_box`): a ticked box is printed on it.
pub fn box_button(p: &mut Pen, at: Rect, feel: Feel) {
    button(p, at, "", feel);
    let (x, y) = Rect::new(at.x + 5.0, at.y + feel.down as u8 as f32, at.w - 18.0, at.h).middle();
    writing::tick_box(p, (x - 5.0, y - 5.0), true);
}
/// The size of a file, `120 KB`
pub fn kilobytes(w: &Words, n: u64) -> String {
    // tr: {0} kilobytes, with the sign that is used for them
    w.trf("{0} KB", "{0} KB", &[&n])
}
/// `1.5 MB`, in tenths
pub fn megabytes(w: &Words, tenths: u32) -> String {
    // tr: {0} megabytes, with the sign that is used for them
    w.trf("{0} MB", "{0} MB", &[&w.tenths(tenths)])
}
/// A name label with its red border, stuck on by hand: `tilt` in radians, at most 0.05. Its middle lies at `(x, y)`. As wide as
/// the name needs, at most `most`. Returns how wide it is.
pub fn label(p: &mut Pen, (x, y): (f32, f32), most: f32, name: &str, tilt: f32) -> f32 {
    let f = p.t.fitting(p.font(), most - 18.0, name);
    let w = (p.t.width(f, name) as f32 + 26.0).clamp(64.0, most);
    let h = if p.large { 28.0 } else { 24.0 };
    let on = Askew::new((x, y), tilt);
    let at = Rect::new(-w / 2.0, -h / 2.0, w, h);
    on.nine(p.l, &art::SHADOW, at.inset(-8.0).moved(0.5, 1.0), SHADE.fade(0.7), 0.0);
    // its picture has a clear rim
    on.nine(p.l, &art::LABEL, at.inset(-1.0), Rgba::WHITE, 0.0);
    let name = fitting(p.t, f, name, at.w - 18.0);
    stepping(p.l, p.t, f, &on, h, &name);
    w
}
/// A slow photograph needs one repaint when the label appears, none for the time in between.
#[derive(Default)]
pub(crate) struct PhotoWait(u16);
impl PhotoWait {
    const DELAY: u16 = 500;
    pub fn step(&mut self, dt: u32, waiting: bool) -> bool {
        let was = self.shown();
        if !waiting {
            self.0 = 0;
        } else if !was {
            self.0 += dt.min(Self::DELAY as u32) as u16;
        }
        self.shown() != was
    }
    pub fn shown(&self) -> bool {
        self.0 >= Self::DELAY
    }
    pub fn rest(&self) -> u32 {
        if self.0 == 0 || self.shown() {
            u32::MAX
        } else {
            (Self::DELAY - self.0) as u32
        }
    }
    pub fn draw(&self, p: &mut Pen, at: (f32, f32)) {
        if self.shown() {
            let word = p.tr("읽는 중", "Loading");
            // The small print's dots also fit scripts that would have to be reshaped on every redraw.
            let word = if ft_text::turn::needed(word) { "…" } else { word };
            label(p, at, 300.0, word, 0.0);
        }
    }
}

/// Letters keep whole points: they step down along a label that lies askew instead of being smeared.
fn stepping(l: &mut List, t: &mut Type, f: Font, on: &Askew, h: f32, name: &str) {
    let half = t.width(f, name) as f32 / 2.0;
    let top = t.centre(f, Rect::new(0.0, -h / 2.0, 0.0, h)).y;
    t.climb(l, f, INK, name, &|a| {
        let (x, y) = on.at(a - half, 0.0);
        (x, libm::roundf(y) + top)
    });
}

/// As much of a name as there is room for, with `…` where it was cut
pub fn fitting<'s>(t: &Type, f: Font, s: &'s str, room: f32) -> Cow<'s, str> {
    if t.width(f, s) as f32 <= room {
        return s.into();
    }
    let mut w = t.letter(f, '…');
    let fits = s.char_indices().take_while(|(_, c)| {
        w += t.letter(f, *c);
        w as f32 <= room
    });
    let end = fits.last().map_or(0, |(i, c)| i + c.len_utf8());
    ft_text::marks::lost(s, end, t.width(f, s) - room as i32, "cut");
    // "Keeper,…" reads like a slip of the pen
    let blank = |c: char| c.is_whitespace() || matches!(c, ',' | '.' | '-' | '(' | '·' | ':');
    let mut cut = String::from(s[..end].trim_end_matches(blank));
    cut.push('…');
    cut.into()
}
/// A place on something that lies turned round its middle
#[derive(Clone, Copy, Debug)]
pub struct Askew {
    middle: (f32, f32),
    sin: f32,
    cos: f32,
}
impl Askew {
    /// `angle` in radians, clockwise
    pub fn new(middle: (f32, f32), angle: f32) -> Askew {
        let (sin, cos) = ft_draw::mat::sin_cos(angle);
        Askew { middle, sin, cos }
    }
    /// `x`, `y` from its middle
    pub fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.middle.0 + x * self.cos - y * self.sin, self.middle.1 + x * self.sin + y * self.cos)
    }
    /// The way back: where the pen is, seen from its middle
    pub fn from(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let (x, y) = (x - self.middle.0, y - self.middle.1);
        (x * self.cos + y * self.sin, y * self.cos - x * self.sin)
    }
    pub fn corners(&self, r: Rect) -> [(f32, f32); 4] {
        corners_of(r).map(|(x, y)| self.at(x, y))
    }
    /// `List::nine` with `r` seen from the middle. The parts between the corners are stretched.
    pub fn nine(&self, l: &mut List, n: &Nine, r: Rect, c: Rgba, z: f32) {
        let (s, [a, b, d, e]) = (&n.sprite, n.edge.map(f32::from));
        let (u, v) = ((s.x as f32, s.w as f32), (s.y as f32, s.h as f32));
        let xs = [(r.x, u.0), (r.x + a, u.0 + a), (r.x + r.w - d, u.0 + u.1 - d), (r.x + r.w, u.0 + u.1)];
        let ys = [(r.y, v.0), (r.y + b, v.0 + b), (r.y + r.h - e, v.0 + v.1 - e), (r.y + r.h, v.0 + v.1)];
        for y in ys.windows(2) {
            for x in xs.windows(2) {
                let to = [(x[0], y[0]), (x[1], y[0]), (x[0], y[1]), (x[1], y[1])];
                l.quad(
                    s.tex,
                    Blend::Alpha,
                    to.map(|(x, y)| self.at(x.0, y.0)),
                    to.map(|(x, y)| (x.1, y.1)),
                    [c; 4],
                    [z; 4],
                );
            }
        }
    }
}

/// Time since a page came up, song and clock: what makes a page draw again although nobody touches it
#[derive(Default)]
pub(crate) struct Clock(u32);
impl Clock {
    pub(crate) fn step(&mut self, m: &Moment) -> bool {
        let now = m.model.now();
        let v = (now.ms / 1000) ^ (now.id << 12) ^ ((now.state as u32) << 28) ^ ((now.starred as u32) << 27);
        core::mem::replace(&mut self.0, v) != v
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    /// The name of a file that is written from the right: its first letter stands on the right of the label.
    #[test]
    fn a_label_from_the_right() {
        let mut t = Type::new();
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/body.ftf");
        t.add(Font::Body, std::fs::read(file).unwrap()).unwrap();
        let mut first = |name: &str| {
            let mut l = List::default();
            stepping(&mut l, &mut t, Font::Body, &Askew::new((100.0, 100.0), 0.0), 24.0, name);
            (l.verts[0].u, l.verts[0].v)
        };
        assert_eq!(first("\u{5D0} (ab)"), first("(ab)"));
        assert_ne!(first("\u{5D0} (ab)"), first("\u{5D0}"));
    }
    /// A place wider than the picture of the button: the name stays on the picture.
    #[test]
    fn a_name_stays_on_its_button() {
        let demo = ft_view::demo::Demo::new();
        let m = Moment { model: &demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut t = Type::new();
        for (f, name) in [(Font::Body, "body"), (Font::Small, "small")] {
            let file = std::format!("{}/../../assets/fonts/{name}.ftf", env!("CARGO_MANIFEST_DIR"));
            t.add(f, std::fs::read(file).unwrap()).unwrap();
        }
        for w in [87.0, 104.0, 119.0, 140.0] {
            let mut l = List::default();
            let mut p = Pen::new(&m, &mut l, &mut t);
            let at = Rect::new(100.0, 100.0, w, 36.0);
            button(&mut p, at, "WWWWWWWWWWWWWWWWWWWWWWWW", Feel::default());
            let picture = WIDE.into_iter().rfind(|b| *b <= w).unwrap();
            let (left, right) = (at.middle().0 - picture / 2.0 + 2.0, at.middle().0 + picture / 2.0 - 8.0);
            // the letters are the only ones in the colour of ink
            let ink = l.verts.iter().filter(|v| v.rgba == INK.0).map(|v| v.x as f32 / 16.0);
            let (a, b) = ink.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
            assert!(a >= left && b <= right && b > a, "{w}: {a} to {b}, not {left} to {right}");
        }
    }
}
