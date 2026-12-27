// SPDX-License-Identifier: GPL-3.0-only
//! What is seen of the notepad. The pad lies across both screens: while somebody writes with the keys the whole leaf is above,
//! and when it is pulled down the text goes on from the upper screen onto the lower one.
use super::{Keep, Key, Pad, Paper, State, ABOVE, UNDER, WRITTEN};
use crate::{
    art::note as art,
    kit::{self, Pen, Ruling, Side, Stock, Writing},
};
use alloc::{format, string::String, vec::Vec};
use ft_base::{files, Error};
use ft_draw::{Align, Font, Rect, Rgba, Type};

/// The text on the lower screen. The bar and the erasers lie on the foot of the sheet.
pub const BELOW: Rect = Rect::new(20.0, 6.0, 280.0, 162.0);
/// The leaf above: its upper edge while somebody writes with the keys, and its left one
const EDGE: f32 = 18.0;
const LEFT: f32 = 36.0;
const WIDE: f32 = 328.0;
/// From the edge to the head, and to the first line
const HEAD: f32 = 15.0;
const FIRST: f32 = 36.0;
/// From one bow of the wire to the next
const LOOPS: f32 = 16.0;

impl Pad {
    /// Letters and lines as the settings and the chosen paper want them
    fn lay_out(&mut self, p: &Pen) {
        let named = |k: Key| (k, name(p, k));
        self.rows = [row(p.t, &ABOVE.map(named)), row(p.t, &UNDER.map(named))];
        let f = p.font();
        let step = if p.large { 22.0 } else { 18.0 };
        let set = |w: &mut Writing, at: Rect, squares: bool| {
            let new = if squares { Writing::squares(at, f, 20.0) } else { Writing::lines(at, f, step) };
            (w.at, w.font, w.step, w.squares) = (new.at, new.font, new.step, new.squares);
        };
        let squares = self.paper == Paper::Squares;
        set(&mut self.below, BELOW, squares);
        let left = LEFT + 24.0 - self.aside();
        let Some(w) = &mut self.writer else { return };
        set(&mut w.writing, Rect::new(left, EDGE + FIRST, 280.0, 240.0 - EDGE - FIRST - 3.0), squares);
        let was = w.writing.top;
        w.writing.fit(p, &mut w.editor);
        self.below.fit(p, &mut w.editor);
        if was != w.writing.top && !self.down {
            self.leaf = (0.0, w.writing.top > was);
        }
    }
    /// The leaf makes room for the photograph.
    fn aside(&self) -> f32 {
        libm::roundf(28.0 * kit::ease(self.slid) * (1.0 - kit::ease(self.came)))
    }
    fn ruling(&self, w: &Writing, at: Rect) -> (Ruling, f32) {
        match self.paper {
            Paper::Plain => (Ruling::Plain, 0.0),
            Paper::Grid => (Ruling::Grid(w.step), w.at.y - at.y + w.step),
            _ => w.ruling(at),
        }
    }
    pub(super) fn above(&mut self, p: &mut Pen) {
        kit::mat(p, Side::Top);
        self.lay_out(p);
        let came = kit::ease(self.came);
        let Some(w) = &self.writer else { return };
        let pitch = if w.writing.squares > 0 { w.writing.step * 1.25 } else { w.writing.step };
        // where the first line of the text would stand: on the leaf alone, and on the one that hangs onto the lower screen
        let first = w.writing.top;
        // a line begins on the lower screen; the one before it ends above the hinge
        let hung = 237.0 - self.below.top as f32 * pitch;
        let alone = w.writing.at.y - first as f32 * pitch;
        let line = libm::roundf(alone + (hung - alone) * came);
        let edge = libm::roundf(EDGE + (hung - FIRST - EDGE) * came);
        let left = LEFT - self.aside();
        self.cover(p, left, edge);
        let sheet = Rect::new(left, edge.max(-40.0), WIDE, 260.0 - edge.max(-40.0));
        kit::shadow(p, sheet, 2.0);
        // the leaves below it
        for i in [2.0, 1.0] {
            kit::sheet_of(p, sheet.moved(i, 0.0), Stock::White, Ruling::Plain, 0.0);
        }
        let from = ((edge + FIRST - line) / pitch).max(-line / pitch).max(0.0);
        let from = libm::ceilf(from - 0.1) as usize;
        let mut on = Writing::lines(w.writing.at, w.writing.font, w.writing.step);
        (on.squares, on.top) = (w.writing.squares, from);
        on.at.y = line + from as f32 * pitch;
        // on its way the last line is cut by the edge of the screen, at rest none is
        let rows = (if (0.01..0.99).contains(&came) { 240.0 } else { 238.0 - w.writing.step } - on.at.y) / pitch + 0.99;
        on.at.h = libm::floorf(rows).max(0.0) * pitch;
        let (ruling, down) = self.ruling(&on, sheet);
        kit::sheet_of(p, sheet, Stock::White, ruling, down);
        if edge > -FIRST {
            self.head(p, sheet, edge);
        }
        if on.at.h > 0.0 && matches!(self.state, State::Here) {
            let cursor = self.find.is_some() || self.blink % 2 == 0 || self.down;
            on.draw(p, &w.editor, kit::INK, cursor);
        }
        self.leaf(p, sheet);
        if edge > -30.0 {
            let mut x = left + 12.0;
            while x < left + WIDE - 20.0 {
                p.l.sprite(&art::LOOP, x, edge - 12.0, Rgba::WHITE, 0.0);
                x += LOOPS;
            }
        }
        self.photograph(p, edge, came);
        self.says(p, sheet);
    }
    /// The leaf that goes over the wire, or comes back
    fn leaf(&self, p: &mut Pen, sheet: Rect) {
        let (t, up) = self.leaf;
        if t >= 1.0 {
            return;
        }
        let t = if up { t } else { 1.0 - t };
        let h = libm::roundf(sheet.h * libm::cosf(t * core::f32::consts::FRAC_PI_2));
        let at = Rect { h: h.max(2.0), ..sheet };
        kit::shadow(p, at, 1.0 + 5.0 * t);
        kit::sheet_of(p, at, Stock::White, Ruling::Plain, 0.0);
        p.l.rect(at, Rgba([90, 70, 40, 10 + (70.0 * t) as u8]), 0.0);
    }
    /// The cover is folded back over the wire.
    fn cover(&self, p: &mut Pen, left: f32, edge: f32) {
        if edge < 2.0 {
            return;
        }
        let at = Rect::new(left - 1.0, edge - 226.0, WIDE + 3.0, 230.0);
        kit::paper(p, at, Stock::Kraft, Ruling::Plain, 0.0);
        // the mark of the maker, printed on the board
        let at = Rect::new(left, edge - 42.0, WIDE, 14.0);
        p.t.label(p.l, Font::Small, at, Align::Middle, Rgba([96, 66, 34, 150]), "FLIPTUNE");
    }
    fn head(&self, p: &mut Pen, sheet: Rect, edge: f32) {
        p.turned(2.0 * sheet.x + WIDE, |p| self.heading(p, sheet, edge));
    }
    fn heading(&self, p: &mut Pen, sheet: Rect, edge: f32) {
        let y = edge + HEAD;
        // the photograph lies over the corner
        let (x, w) = (sheet.x + 24.0, WIDE - 48.0 - libm::ceilf(self.aside() * 0.9));
        let c = kit::FAINT;
        if let State::Shut(_, path) = &self.state {
            p.t.label(p.l, Font::Small, Rect::new(x, y, w, 14.0), Align::Left, c, files::name(path));
            return;
        }
        let right = match self.keep.note() {
            Some(n) => {
                let d = if n.date.year == 0 { self.today } else { n.date };
                p.words.day(&d)
            }
            None => String::new(),
        };
        let used = p.t.width(Font::Small, &right) as f32;
        p.t.label(p.l, Font::Small, Rect::new(x, y, w, 14.0), Align::Right, c, &right);
        // the number of the leaf stands in the middle, as it is printed on such pads
        let page = self.writer.as_ref().map_or((0, 1), |w| w.writing.page(&w.editor));
        let room = if page.1 > 1 && !self.down {
            let at = Rect::new(x, y, w, 14.0);
            p.t.label(p.l, Font::Small, at, Align::Middle, c, &format!("{}/{}", page.0 + 1, page.1));
            w / 2.0 - 24.0
        } else {
            w - used - 14.0
        };
        let left = match &self.keep {
            Keep::Card(k) => files::name(&k.path).into(),
            Keep::Drawer(k) if k.note.song.title.is_empty() => return,
            Keep::Drawer(k) => format!("♪ {}", k.note.song.title),
        };
        p.t.label(p.l, Font::Small, Rect::new(x, y, room, 14.0), Align::Left, c, &left);
    }
    /// Beside the leaf under a clip, or large on the cover
    fn photograph(&mut self, p: &mut Pen, edge: f32, came: f32) {
        let Some(s) = self.photo.get().filter(|_| self.slid > 0.0) else { return };
        let (w, h) = s.size();
        let mix = |a: f32, b: f32| a + (b - a) * came;
        let small = 78.0 / w.max(h);
        let size = mix(small, (150.0 / h).min(210.0 / w));
        let (x, y) = (mix(352.0 + 70.0 * (1.0 - kit::ease(self.slid)), 200.0), mix(EDGE + 56.0, edge - 100.0));
        if y < -120.0 {
            return;
        }
        let angle = mix(0.05, -0.012);
        let (fw, fh) = (w * size + 8.0, h * size + 8.0);
        let on = kit::askew(p, (x, y), (fw, fh), angle, Stock::White, Ruling::Plain, 0.0);
        p.l.turned(&s, x, y, angle, size, Rgba::WHITE, 0.0);
        let (cx, cy) = on.at(-fw / 2.0 + mix(12.0, 20.0), -fh / 2.0 + 10.0);
        p.l.turned(&art::PIN, cx, cy, angle - 0.04, 1.0, Rgba::WHITE, 0.0);
    }
    /// What went wrong, and what was done, on a label at the foot of the upper screen
    fn says(&self, p: &mut Pen, sheet: Rect) {
        // on the leaf, or on the cover where that hangs over the hinge
        let middle = (sheet.x + WIDE / 2.0, if sheet.y > 100.0 { sheet.y - 78.0 } else { 219.0 });
        match &self.state {
            State::Reading(..) => {
                if self.waited > 400 {
                    kit::label(p, (middle.0, 120.0), 300.0, p.tr("읽는 중", "Loading"), 0.0);
                }
                return;
            }
            State::Shut(e, _) => {
                let s = match e {
                    // tr: a text file is larger than 64 KB, so it can only be read
                    Error::TooBig => p.tr("글이 너무 길어 고칠 수 없음", "Text too long to edit"),
                    e if *e == WRITTEN => p.tr("카드에 쓸 수 없음", "Can't write to the card"),
                    Error::NoMemory => p.tr("메모리 부족", "Not enough memory"),
                    _ => p.tr("읽을 수 없는 파일", "Can't read this file"),
                };
                kit::label(p, (middle.0, 120.0), 300.0, s, -0.01);
                return;
            }
            State::Here => {}
        }
        let failed = self.keep.failed().filter(|_| self.keep.unsaved()).map(|e| match e {
            Error::Full => p.tr("카드 가득 참", "Card full"),
            _ => p.tr("저장하지 못함", "Not saved"),
        });
        if let Some(s) = failed.or(self.said.map(|s| p.say(s.0))) {
            kit::label(p, middle, 300.0, s, 0.0);
        } else {
            self.photo_wait.draw(p, middle);
        }
    }
    pub(super) fn beneath(&mut self, p: &mut Pen) {
        kit::mat(p, Side::Bottom);
        self.lay_out(p);
        let e = kit::ease(self.came);
        if let (Some(f), true) = (&mut self.find, self.came < 1.0 || !self.down) {
            f.draw(p, false);
        } else if let Some(w) = self.writer.as_ref().filter(|_| e < 1.0 && matches!(self.state, State::Here)) {
            w.draw_keys(p);
            self.erasers(p, false, 0.0);
        }
        if e > 0.0 && self.find.is_none() {
            let up = libm::roundf((e - 1.0) * 214.0);
            let sheet = Rect::new(LEFT - 40.0, up - 6.0, WIDE, 214.0);
            kit::shadow(p, sheet, 2.0);
            let (ruling, from) = self.ruling(&self.below, Rect { y: -6.0, ..sheet });
            kit::sheet_of(p, sheet, Stock::White, ruling, from);
            if let Some(w) = self.writer.as_ref().filter(|_| matches!(self.state, State::Here)) {
                let mut on = Writing::lines(BELOW.moved(0.0, up), self.below.font, self.below.step);
                (on.squares, on.top) = (self.below.squares, self.below.top);
                if e < 1.0 {
                    on.draw(p, &w.editor, kit::INK, true);
                } else {
                    self.below.draw(p, &w.editor, kit::INK, self.blink % 2 == 0 || w.editor.marked().is_some());
                }
                self.erasers(p, true, up);
            }
        }
        self.bar.draw(p);
        if let Some((s, _, _)) = &mut self.sheet {
            s.draw(p);
        }
    }
    fn erasers(&self, p: &mut Pen, under: bool, up: f32) {
        for (k, r) in self.places(under) {
            let r = r.moved(0.0, up);
            let mut feel = self.press.feel(k);
            feel.off = self.is_off(k);
            if k == Key::Box {
                kit::box_button(p, r, feel);
                continue;
            }
            let name = name(p, k);
            kit::button(p, r, name, feel);
            if k == Key::New {
                let (x, y) = r.middle();
                let (x, y) = (x - 4., y + feel.down as u8 as f32);
                let ink = if feel.off { kit::FAINT } else { kit::INK };
                p.l.rect(Rect::new(x - 6., y - 1., 12., 2.), ink, 0.);
                p.l.rect(Rect::new(x - 1., y - 6., 2., 12.), ink, 0.);
            }
        }
    }
}
/// Where the erasers of a row lie. Where long words would lose their end beside the plus, it stays away and gets a place without
/// width: a new sheet is in the menu as well.
pub(super) fn row<'s>(t: &Type, keys: &[(Key, &'s str)]) -> Vec<Rect> {
    // the ones with a sign are narrow, the others are alike as long as their names are short
    let wish = |&(k, s): &(Key, &'s str)| (s, kit::WIDE[!matches!(k, Key::Box | Key::Song | Key::New) as usize]);
    let at = Rect::new(1.0, 0.0, 318.0, kit::HIGH);
    let all = kit::beside(t, at, &keys.iter().map(wish).collect::<Vec<_>>());
    let whole = |(k, r): (&(Key, &str), &Rect)| t.width(Font::Small, k.1) as f32 + 18.0 <= r.w;
    let Some(plus) = keys.iter().position(|k| k.0 == Key::New).filter(|_| !keys.iter().zip(&all).all(whole)) else {
        return all;
    };
    let others: Vec<_> = keys.iter().filter(|k| k.0 != Key::New).map(wish).collect();
    let mut all = kit::beside(t, at, &others);
    all.insert(plus, Rect::default());
    all
}
/// What stands on an eraser
fn name(p: &Pen, k: Key) -> &'static str {
    match k {
        Key::Box | Key::New => "",
        Key::Song => "♪",
        Key::Date => p.tr("날짜", "Date"),
        // tr: pulls the sheet onto the lower screen, where the pen can point at the text
        Key::Sheet => p.tr("펜", "Pen"),
        Key::Copy => p.tr("복사", "Copy"),
        Key::Paste => p.tr("붙이기", "Paste"),
        // tr: brings the keyboard back
        Key::Keys => p.tr("글자판", "Keyboard"),
        Key::More => p.tr("더", "More"),
    }
}
