// SPDX-License-Identifier: GPL-3.0-only
//! Things to do and days to remember: slips under magnets above, the list with its boxes below. What is written on the calendar
//! is written here, too.
use super::{
    date::{self, short},
    lists::{Lists, Which},
    ruled, Carried, Cx, Rows, Shared, Thing,
};
use crate::{
    art::{top as pic, top_snd as snd},
    kit::{
        self, Askew, Board, Choice, Chosen, Did, Editor, Keys, Pen, Press, Ruling, Sheet, Side, Sound, Stock, Tray,
        Writing,
    },
    page,
};
use alloc::{borrow::Cow, format, string::String, vec, vec::Vec};
use ft_base::Date;
use ft_draw::{Align, Font, Rect, Rgba, Sprite, Type};
use ft_drawer::{
    days::Item,
    qr::{self, Code},
};
use ft_text::turn;
use ft_view::{
    input::Phase,
    toy::{Given, Want},
    words::dotted,
};

/// Bytes in one line: a hundred Korean letters
const LETTERS: usize = 300;
const LIST: Rect = Rect::new(24.0, 28.0, 272.0, 175.0);
const TABS: [Rect; 2] = [Rect::new(32.0, 4.0, 108.0, 28.0), Rect::new(144.0, 4.0, 108.0, 28.0)];
/// The strip that is written on while the keys lie below it
const STRIP: Rect = Rect::new(8.0, 4.0, 304.0, 47.0);
/// Erasers in the tray under the keys: the day, every year, away with it
const TOOLS: [(Tool, Rect); 3] = [
    (Tool::Day, Rect::new(52.0, 206.0, 88.0, 28.0)),
    (Tool::Yearly, Rect::new(146.0, 206.0, 88.0, 28.0)),
    (Tool::Remove, Rect::new(240.0, 206.0, 64.0, 28.0)),
];
const MAGNETS: [&Sprite; 4] = [&pic::MAGNET0, &pic::MAGNET1, &pic::MAGNET2, &pic::MAGNET3];
/// Seconds until a slip has fallen from the board
const FALL: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Day,
    Yearly,
    Remove,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    Tab(Which),
    Row(usize),
    Box(usize),
    Tool(Tool),
}
struct Edit {
    slip: Carried,
    /// The list has not taken it, and this has been said
    refused: bool,
    editor: Editor,
    board: Board,
    writing: Writing,
}
struct Place {
    at: (f32, f32),
    size: (f32, f32),
    angle: f32,
}
pub struct Slips {
    which: Which,
    press: Press<On>,
    row: Chosen<usize>,
    rows: Rows,
    edit: Option<Edit>,
    tray: Tray,
    /// The list as signs for another console to look at, sheet by sheet
    codes: Vec<Code>,
    code: usize,
    /// Which slips hang on the board and where; one that falls
    hung: Vec<(Which, usize)>,
    of: Option<(u32, Date)>,
    falls: Option<(Item, Place, f32)>,
    /// How far a new slip still has to come
    comes: f32,
    blink: u64,
}
impl Default for Slips {
    fn default() -> Slips {
        Slips {
            which: Which::Todo,
            press: Press::default(),
            row: Chosen::new(None),
            rows: Rows::default(),
            edit: None,
            tray: Tray::default(),
            codes: Vec::new(),
            code: 0,
            hung: Vec::new(),
            of: None,
            falls: None,
            comes: 0.0,
            blink: 0,
        }
    }
}
/// The pencil goes through a box, or the rubber over it.
pub fn tick(c: &mut Cx, n: usize) {
    let Some(mut item) = c.desk.lists.items(Which::Todo).get(n).cloned() else { return };
    item.done = !item.done;
    if c.desk.lists.set(Which::Todo, Some(n), &item).is_ok() {
        c.noise(if item.done { Sound::Pencil } else { Sound::Rubber });
    }
}
/// As much of a slip as is written goes on its list while the hand still has it: the console is closed.
pub fn keep(desk: &mut Shared, s: &mut Carried) {
    let mut item = s.item.clone();
    if s.which == Which::Days {
        // until its day is chosen it is remembered on the one the calendar lies open at
        item.date = item.date.or(Some(desk.day));
    }
    let same = s.at.and_then(|i| desk.lists.items(s.which).get(i)) == Some(&item);
    if !same && desk.lists.set(s.which, s.at, &item).is_ok() {
        s.at = s.at.or(Some(desk.lists.items(s.which).len() - 1));
    }
}
/// The day a yearly one comes next
fn next(d: &Date, yearly: bool, today: &Date) -> Date {
    if !yearly {
        return *d;
    }
    let on = |y: u16| date::day(y, d.month, d.day.min(date::long(y, d.month)));
    let this = on(today.year);
    if this.days() < today.days() {
        on(today.year + 1)
    } else {
        this
    }
}
/// Breaks a text into lines, at blanks where there are any.
pub fn wrap<'s>(t: &Type, f: Font, s: &'s str, room: f32, most: usize) -> Vec<Cow<'s, str>> {
    let mut lines = Vec::new();
    let s = s.trim();
    let mut rest = s;
    while !rest.is_empty() && lines.len() < most {
        let (mut w, mut end, mut blank) = (0.0, rest.len(), None);
        for (i, ch) in rest.char_indices() {
            w += t.letter(f, ch) as f32;
            if w > room && i > 0 {
                end = blank.unwrap_or(i);
                break;
            }
            if ch == ' ' {
                blank = Some(i);
            }
        }
        // the last line keeps all of it: it is cut where it is written, with the sign for that
        if lines.len() + 1 == most {
            end = rest.len();
        }
        let at = s.len() - rest.len();
        lines.push(turn::line(s, at..at + rest[..end].trim_end().len()));
        rest = rest[end..].trim_start();
    }
    lines
}
impl Slips {
    fn high(large: bool) -> f32 {
        if large {
            28.0
        } else {
            23.0
        }
    }
    fn count(&self, desk: &Shared) -> usize {
        desk.lists.items(self.which).len()
    }
    /// The lines with something on them, and the empty one as long as there is room
    fn lines(&self, desk: &Shared) -> usize {
        self.count(desk) + desk.lists.has_room(self.which) as usize
    }
    fn end(&self, desk: &Shared, large: bool) -> f32 {
        (self.lines(desk) as f32 * Slips::high(large) + 12.0 - LIST.h).max(0.0)
    }
    fn hit(&self, (x, y): (f32, f32), large: bool, count: usize, lines: usize) -> Option<On> {
        if let Some(i) = TABS.iter().position(|t| t.has(x, y) && y < LIST.y) {
            return Some(On::Tab([Which::Todo, Which::Days][i]));
        }
        if !LIST.has(x, y) {
            return None;
        }
        let i = ((y - LIST.y - 6.0 + self.rows.roll.at) / Slips::high(large)).max(0.0) as usize;
        if i >= lines {
            return None;
        }
        Some(if self.which == Which::Todo && x < LIST.x + 28.0 && i < count { On::Box(i) } else { On::Row(i) })
    }
    fn begin(&mut self, c: &mut Cx, slip: Carried) {
        self.which = slip.which;
        self.codes.clear();
        self.row.set(slip.at);
        // a longer line, written on a computer, is not cut
        let mut editor = Editor::new(LETTERS.max(slip.item.text.len()));
        editor.set(&slip.item.text);
        editor.go_to(slip.item.text.len(), false);
        let writing = Writing::lines(Rect::new(STRIP.x + 12.0, STRIP.y + 3.0, STRIP.w - 24.0, 42.0), c.font(), 21.0);
        self.edit = Some(Edit { slip, refused: false, editor, board: Board::new(kit::tongue(c.m)), writing });
        c.noise(Sound::Paper);
    }
    fn write(&mut self, c: &mut Cx, i: usize) {
        let which = self.which;
        let item = match c.desk.lists.items(which).get(i) {
            Some(item) => item.clone(),
            None if !c.desk.lists.has_room(which) => return,
            None => Item { yearly: which == Which::Days, text: String::new(), date: None, done: false },
        };
        let at = (i < c.desk.lists.items(which).len()).then_some(i);
        self.begin(c, Carried { which, at, item, back: page::TODO });
    }
    /// The slip as it is written now, with the date that somebody has written in front
    fn written(lists: &Lists, e: &mut Edit) {
        match lists.read(Which::Todo, e.editor.text()) {
            Some(new) => {
                e.slip.item.date = new.date.or(e.slip.item.date);
                e.slip.item.text = new.text;
            }
            None => e.slip.item.text.clear(),
        }
    }
    /// The keys go away and the slip goes up to the others.
    fn done(&mut self, c: &mut Cx) {
        let Some(mut e) = self.edit.take() else { return };
        let empty = e.editor.text().trim().is_empty();
        Slips::written(&c.desk.lists, &mut e);
        let slip = &e.slip;
        if slip.item.text.is_empty() && !empty {
            // only a date was written: the slip has it now, and what is on that day is still to come
            e.editor.set("");
            c.noise(Sound::Stamp);
            self.edit = Some(e);
            return;
        }
        c.noise(Sound::Paper);
        if empty {
            if let Some(at) = slip.at {
                _ = c.desk.lists.remove(slip.which, at);
            }
        } else if slip.which == Which::Days && slip.item.date.is_none() {
            // a day to remember without a day is none
            return Slips::carry(c, e.slip);
        } else {
            let new = slip.at.is_none();
            if c.desk.lists.set(slip.which, slip.at, &slip.item).is_err() && !e.refused {
                e.refused = true;
                self.edit = Some(e);
                return;
            }
            if new {
                self.comes = 1.0;
                self.row.set(self.count(c.desk).checked_sub(1));
                let (high, n) = (Slips::high(c.large()), self.count(c.desk) as f32);
                self.rows.roll.see(n * high, (n + 1.0) * high, LIST.h - 12.0, self.end(c.desk, c.large()));
            }
        }
        if slip.back != page::TODO {
            c.desk.go = Some(slip.back);
        }
    }
    /// It goes to the calendar, which opens at the day it has.
    fn carry(c: &mut Cx, slip: Carried) {
        if let Some(d) = slip.item.date.filter(|d| (date::FIRST..=date::LAST).contains(&d.year)) {
            c.desk.day = d;
        }
        c.desk.carried = Some(slip);
        c.desk.go = Some(page::CALENDAR);
    }
    fn tool(&mut self, c: &mut Cx, t: Tool) {
        let Some(e) = &mut self.edit else { return };
        match t {
            Tool::Yearly => {
                e.slip.item.yearly = !e.slip.item.yearly;
                c.noise(Sound::Pencil);
            }
            Tool::Day => {
                Slips::written(&c.desk.lists, e);
                if let Some(e) = self.edit.take() {
                    Slips::carry(c, e.slip);
                }
            }
            Tool::Remove => {
                e.editor.set("");
                self.done(c);
            }
        }
    }
    fn typing(&mut self, c: &mut Cx) -> bool {
        let Some(e) = &mut self.edit else { return false };
        let changes = e.editor.changes();
        let mut draw = e.board.step(c.m, c.i, c.hand, &mut c.desk.noise, c.out, &mut e.editor);
        draw |= e.writing.touch(&mut e.editor, &c.hand.finger, c.i.now);
        let a = c.hand.keys.again;
        for (k, way) in [
            (Keys::LEFT, kit::Way::Left),
            (Keys::RIGHT, kit::Way::Right),
            (Keys::UP, kit::Way::Up),
            (Keys::DOWN, kit::Way::Down),
        ] {
            if a.has(k) {
                e.editor.go(way, false);
                draw = true;
            }
        }
        if c.hand.keys.down.has(Keys::Y) {
            e.editor.undo();
            draw = true;
        }
        if changes != e.editor.changes() {
            draw = true;
        }
        if e.editor.text().contains('\n') || c.hand.keys.down.has(Keys::A) {
            let line = e.editor.text().replace('\n', "");
            e.editor.set(&line);
            self.done(c);
            return true;
        }
        let days = self.which == Which::Days;
        let hit = |(x, y): (f32, f32)| {
            TOOLS.iter().find(|t| t.1.has(x, y) && (days || t.0 != Tool::Yearly)).map(|t| On::Tool(t.0))
        };
        match self.press.step(&c.hand.finger, hit) {
            Did::Down(_) => c.noise(Sound::Rubber),
            Did::Tap(On::Tool(t)) => self.tool(c, t),
            _ => {}
        }
        draw |= self.press.moves(c.m.dt) | self.tray.step(c.m, c.hand);
        if core::mem::take(&mut self.tray.back) {
            self.done(c);
            return true;
        }
        let blink = c.i.now / 500;
        draw | (core::mem::replace(&mut self.blink, blink) != blink)
    }
    /// What is still to be done, as many as go on one sheet of signs, sheet after sheet
    fn send(&mut self, c: &Cx) {
        let today = c.today();
        let mut sheets = vec![String::new()];
        for i in c.desk.lists.items(self.which).iter().filter(|i| !i.done) {
            let mut line = i.date.map_or(String::new(), |d| format!("{} ", short(&d, &today, c.m.model.words())));
            line += &i.text;
            line.truncate((0..=260.min(line.len())).rev().find(|&n| line.is_char_boundary(n)).unwrap_or(0));
            if sheets.last().is_some_and(|s| s.len() + line.len() + 1 > 271) {
                sheets.push(String::new());
            }
            if let Some(s) = sheets.last_mut() {
                if !s.is_empty() {
                    s.push('\n');
                }
                s.push_str(&line);
            }
        }
        self.codes = sheets.iter().filter_map(|s| qr::make(s).ok()).collect();
        self.code = 0;
    }
    /// What hangs on the board: the next days, and what is to be done, those with a date first
    fn hang(&mut self, desk: &Shared, today: &Date) {
        let mut days: Vec<_> = desk
            .lists
            .items(Which::Days)
            .iter()
            .enumerate()
            .filter_map(|(i, d)| Some((next(&d.date?, d.yearly, today).days(), i)))
            .collect();
        // what is over comes after what is still to come
        days.sort_by_key(|&(d, i)| (d < today.days(), (d - today.days()).abs(), i));
        let mut todo: Vec<_> = desk
            .lists
            .items(Which::Todo)
            .iter()
            .enumerate()
            .filter(|i| !i.1.done)
            .map(|(i, t)| (t.date.map_or(i32::MAX, |d| d.days()), i))
            .collect();
        todo.sort();
        let left = days.len().min(3);
        let most = if left > 0 { 6 } else { 9 };
        self.hung = days.iter().take(left).map(|d| (Which::Days, d.1)).collect();
        self.hung.extend(todo.iter().take(most).map(|t| (Which::Todo, t.1)));
    }
    fn place(&self, n: usize) -> Place {
        let days = self.hung.iter().filter(|h| h.0 == Which::Days).count();
        let angle = [-0.03, 0.02, 0.035, -0.015, 0.025, -0.035, 0.01, -0.025, 0.03][n % 9];
        if n < days {
            return Place { at: (68.0, 56.0 + n as f32 * 63.0), size: (92.0, 52.0), angle };
        }
        let (n, cols) = (n - days, if days > 0 { 2 } else { 3 });
        let (left, wide) = if days > 0 { (122.0, 128.0) } else { (24.0, 118.0) };
        let (x, y) = ((n % cols) as f32, (n / cols) as f32);
        let drop = [0.0, 3.0, -2.0][(n * 2 + n / 3) % 3];
        Place { at: (left + (x + 0.5) * wide, 56.0 + y * 63.0 + drop), size: (wide - 10.0, 54.0), angle }
    }
    fn sheet(p: &mut Pen, which: Which, w: &Place) {
        let stock = if which == Which::Days { Stock::White } else { Stock::Cream };
        kit::askew(p, w.at, w.size, w.angle, stock, Ruling::Plain, 0.0);
    }
    fn magnet(p: &mut Pen, w: &Place, magnet: usize) {
        let on = Askew::new(w.at, w.angle);
        let (x, y) = on.at(((magnet * 7) % 5) as f32 * 3.0 - 6.0, -w.size.1 / 2.0 + 3.0);
        p.l.sprite(MAGNETS[magnet % 4], libm::roundf(x - 10.0), libm::roundf(y - 10.0), Rgba::WHITE, 0.0);
    }
    fn words(p: &mut Pen, item: &Item, which: Which, w: &Place, today: &Date) {
        let on = Askew::new(w.at, w.angle);
        let left = -w.size.0 / 2.0 + 8.0;
        let room = w.size.0 - 14.0;
        if which == Which::Days {
            let d = item.date.map(|d| next(&d, item.yearly, today)).unwrap_or(*today);
            let left_over = date::until(&d, today, p.words);
            let size = (p.t.width(Font::Pen, &left_over) as f32).min(room);
            let ink = if d == *today { kit::RED } else { kit::BLUE };
            p.hand(on.at(-size / 2.0, -14.0), w.angle, room, ink, &left_over);
            let wide = (p.t.width(Font::Pen, &item.text) as f32).min(room);
            p.hand(on.at(-wide / 2.0, 4.0), w.angle, room, kit::INK, &item.text);
        } else {
            let mut y = -13.0;
            if let Some(d) = item.date {
                let late = d.days() < today.days();
                // the date in pencil, one that is over in red
                let ink = if late { kit::RED } else { kit::PENCIL };
                let s = short(&d, today, p.words);
                let aside = if p.from_right() { room - p.t.width(Font::Pen, &s) as f32 * 0.8 } else { 0.0 };
                p.write_large(Font::Pen, on.at(left + aside, y - 6.0), w.angle, 0.8, ink, &s);
                y += 10.0;
            }
            // under a date there is room for two lines of a smaller hand
            let whole = p.t.width(Font::Pen, &item.text) as f32 <= room * 1.15;
            let size: f32 = if item.date.is_some() && !whole { 0.74 } else { 1.0 };
            let all =
                if whole { vec![item.text.as_str().into()] } else { wrap(p.t, Font::Pen, &item.text, room / size, 2) };
            if all.len() == 1 && item.date.is_none() {
                y += 9.0;
            }
            for line in all {
                let line = kit::fitting(p.t, Font::Pen, &line, room * 1.15 / size);
                let size = size.min(room / p.t.width(Font::Pen, &line).max(1) as f32);
                let left = if p.from_right() || ft_text::turn::from_right(&line) {
                    left + (room - p.t.width(Font::Pen, &line) as f32 * size).max(0.0)
                } else {
                    left
                };
                p.write_large(Font::Pen, on.at(left, y), w.angle, size, kit::INK, &line);
                y += 18.0 * size.max(0.74);
            }
        }
    }
    fn board(&self, p: &mut Pen, desk: &Shared) {
        let today = date::only(&p.m.model.status().date);
        let hung = self.hung.iter().enumerate().filter_map(|(n, &(w, i))| {
            let item = desk.lists.items(w).get(i)?;
            let mut at = self.place(n);
            // the new one is the last of the list: it comes from below
            if self.comes > 0.0 && w == self.which && i + 1 == desk.lists.items(w).len() {
                at.at.1 += self.comes * self.comes * 230.0;
                at.angle += self.comes * 0.2;
            }
            Some((item, w, at, i + (w == Which::Days) as usize * 2))
        });
        // all the paper, then all that is written, then the magnets: the fewer changes, the sooner it is drawn
        let hung: Vec<_> = hung.collect();
        hung.iter().for_each(|h| Slips::sheet(p, h.1, &h.2));
        for w in [Which::Days, Which::Todo] {
            hung.iter().filter(|h| h.1 == w).for_each(|h| Slips::words(p, h.0, w, &h.2, &today));
        }
        hung.iter().for_each(|h| Slips::magnet(p, &h.2, h.3));
        if self.hung.is_empty() {
            // nothing hangs there: they wait together in a corner
            for (m, (x, y)) in MAGNETS.iter().zip([(334.0, 194.0), (353.0, 189.0), (341.0, 176.0), (360.0, 171.0)]) {
                p.l.sprite(m, x, y, Rgba::WHITE, 0.0);
            }
        }
        let open = desk.lists.items(Which::Todo).iter().filter(|i| !i.done).count();
        let seen = self.hung.iter().filter(|h| h.0 == Which::Todo).count();
        if open > seen {
            let s = format!("+{}", open - seen);
            let w = p.t.width(Font::Pen, &s) as f32;
            p.t.draw(p.l, Font::Pen, 374.0 - w, 203.0, Rgba::hex(0x2C3E66), &s);
        }
        if let Some((item, w, t)) = &self.falls {
            let at = Place { at: (w.at.0 + 14.0 * t, w.at.1 + 260.0 * t * t), angle: w.angle + 0.5 * t, ..*w };
            Slips::sheet(p, Which::Todo, &at);
            Slips::words(p, item, Which::Todo, &at, &today);
            Slips::magnet(p, &at, 0);
        }
    }
    fn signs(&self, p: &mut Pen) {
        let Some(c) = self.codes.get(self.code) else { return };
        let dot = libm::floorf(200.0 / (c.side + 8) as f32).max(1.0);
        let size = dot * c.side as f32;
        let (x, y) = (libm::floorf(200.0 - size / 2.0), libm::floorf(118.0 - size / 2.0));
        let on = Rect::new(x - 4.0 * dot, y - 4.0 * dot, size + 8.0 * dot, size + 8.0 * dot);
        let more = if self.codes.len() > 1 { 14.0 } else { 0.0 };
        kit::paper(p, Rect { h: on.h + more, ..on }, Stock::White, Ruling::Plain, 0.0);
        // black on white for the camera of the other one: whole runs of a row at once
        p.l.rect(on, Rgba::WHITE, 0.0);
        for row in 0..c.side {
            let mut col = 0;
            while col < c.side {
                let long = c.modules[row * c.side + col..(row + 1) * c.side].iter().take_while(|&&m| m != 0).count();
                if long > 0 {
                    let r = Rect::new(x + col as f32 * dot, y + row as f32 * dot, long as f32 * dot, dot);
                    p.l.rect(r, Rgba::hex(0x101010), 0.0);
                }
                col += long.max(1);
            }
        }
        if self.codes.len() > 1 {
            let s = format!("{} / {}", self.code + 1, self.codes.len());
            p.t.label(p.l, Font::Body, Rect::new(on.x, on.y + on.h - 6.0, on.w, 18.0), Align::Middle, kit::INK, &s);
        }
    }
    fn tabs(&self, p: &mut Pen) {
        // tr(Days): days to remember: birthdays, holidays
        let names = [p.tr("할 일", "To do"), p.tr("기념일", "Special days")];
        let f = p.font();
        for front in [false, true] {
            for (i, r) in TABS.iter().enumerate() {
                if (self.which as usize == i) != front {
                    continue;
                }
                let r = if front { Rect { h: LIST.y - r.y + 6.0, ..*r } } else { r.moved(0.0, 3.0) };
                p.l.clip(Some(Rect::new(0.0, 0.0, 320.0, LIST.y + front as u8 as f32)));
                kit::paper(p, r, Stock::Cream, Ruling::Plain, 0.0);
                if !front {
                    p.l.rect(r, Rgba::hex(0x6B5B3C).fade(0.20), 0.0);
                }
                let c = if front { kit::INK } else { kit::FAINT };
                p.t.label(p.l, f, Rect { h: 24.0, ..r }, Align::Middle, c, names[i]);
                p.l.clip(None);
            }
            if !front {
                kit::paper(p, LIST, Stock::Cream, Ruling::Plain, 0.0);
            }
        }
    }
    fn list(&self, p: &mut Pen, desk: &Shared) {
        let today = date::only(&p.m.model.status().date);
        let (high, f) = (Slips::high(p.large), p.font());
        let items = desk.lists.items(self.which);
        self.tabs(p);
        ruled(p, LIST, high, 6.0 - self.rows.roll.at);
        if !desk.lists.is_there(self.which) {
            return desk.wrong(p);
        }
        p.l.clip(Some(LIST.inset(1.0)));
        let rows = (0..self.lines(desk)).map(|i| (i, LIST.y + 6.0 + i as f32 * high - self.rows.roll.at));
        let rows = rows.filter(|r| r.1 + high >= LIST.y && r.1 <= LIST.y + LIST.h);
        // all lines, all boxes, all words of a size: the fewer changes, the sooner it is drawn
        let rows: Vec<_> = rows.map(|(i, y)| (i, items.get(i), libm::roundf(y))).collect();
        let line = |y: f32| Rect::new(LIST.x + 30.0, y, LIST.w - 40.0, high - 1.0);
        for &(_, item, y) in &rows {
            let (x, y) = (LIST.x + 12.0, y + libm::floorf(high / 2.0) - 5.0);
            if self.which == Which::Todo {
                kit::tick_box(p, (x, y), item.is_some_and(|i| i.done));
            } else {
                let c = Rgba::WHITE.fade(if item.is_some() { 1.0 } else { 0.35 });
                p.l.sprite(&pic::STAR, x - 3.0, y - 4.0, c, 0.0);
            }
        }
        let when = |p: &Pen, item: &Item| match item.date {
            Some(d) if self.which == Which::Days && item.yearly => {
                // tr: key: the day comes back every year; very short
                dotted(&[p.tr("해마다", "Yearly").into(), p.words.day(&d)])
            }
            Some(d) => short(&d, &today, p.words),
            None => String::new(),
        };
        for &(_, item, y) in &rows {
            let Some(item) = item else { continue };
            let late = !item.done && item.date.is_some_and(|d| d.days() <= today.days());
            let c = if late && self.which == Which::Todo { kit::RED } else { kit::FAINT };
            let s = when(p, item);
            p.t.label(p.l, Font::Body, line(y), Align::Right, c, &s);
        }
        let mut wide = vec![0.0; rows.len()];
        for (&(_, item, y), wide) in rows.iter().zip(&mut wide) {
            let Some(item) = item else { continue };
            let w = p.t.width(Font::Body, &when(p, item)) as f32;
            let text = kit::fitting(p.t, f, &item.text, line(y).w - w - 8.0);
            p.t.label(p.l, f, line(y), Align::Left, if item.done { kit::FAINT } else { kit::INK }, &text);
            *wide = p.t.width(f, &text) as f32;
        }
        for (&(i, item, y), w) in rows.iter().zip(wide) {
            if item.is_some_and(|i| i.done) {
                let (x, y) = (line(y).x, y + high / 2.0);
                kit::stroke(p, (x - 2.0, y + 1.0), (x + w + 3.0, y - 1.0), i as u32, 1.0, kit::PENCIL);
            }
            let round = self.row.round(i);
            if round > 0.0 {
                kit::circle(p, Rect::new(LIST.x + 5.0, y + 1.0, (w + 36.0).max(28.0), high - 3.0), i as u32, round);
            }
        }
        p.l.clip(None);
        desk.wrong(p);
    }
    fn keys(&mut self, p: &mut Pen) {
        let today = date::only(&p.m.model.status().date);
        kit::mat(p, Side::Bottom);
        let Some(e) = &mut self.edit else { return };
        e.writing.fit(p, &mut e.editor);
        let (ruling, from) = e.writing.ruling(STRIP);
        kit::paper(p, STRIP, Stock::Cream, ruling, from);
        e.writing.draw(p, &e.editor, kit::INK, self.blink % 2 == 0);
        e.board.draw(p);
        self.tray.draw(p);
        let day = e.slip.item.date.map(|d| short(&d, &today, p.words));
        for (t, at) in TOOLS {
            let name = match t {
                Tool::Day => day.as_deref().unwrap_or(p.tr("날짜", "Date")),
                Tool::Yearly if e.slip.which == Which::Todo => continue,
                Tool::Yearly => p.tr("해마다", "Yearly"),
                Tool::Remove => p.tr("지우기", "Delete"),
            };
            let round = (t == Tool::Yearly && e.slip.item.yearly) as u8 as f32;
            kit::button_with(p, at, name, self.press.feel(On::Tool(t)), round);
        }
    }
    fn large_slip(p: &mut Pen, e: &Edit) {
        let on: Askew = kit::askew(p, (200.0, 124.0), (264.0, 138.0), -0.022, Stock::Cream, Ruling::Lines(24.0), 40.0);
        let lines = wrap(p.t, Font::Pen, e.editor.text(), 226.0, 4);
        for (i, line) in lines.into_iter().enumerate() {
            // it is cut, not written smaller than the others
            let line = &kit::fitting(p.t, Font::Pen, &line, 230.0);
            p.hand_on(on.at(-114.0, -47.0 + i as f32 * 24.0), -0.022, 230.0, kit::INK, line);
        }
        if let Some(d) = &e.slip.item.date {
            kit::date_stamp(p, on.at(76.0, 54.0), d, -0.06, d.day as u32);
        }
        let (x, y) = on.at(0.0, -64.0);
        p.l.sprite(MAGNETS[0], x - 10.0, y - 10.0, Rgba::WHITE, 0.0);
        if e.refused {
            kit::label(p, (290.0, 34.0), 180.0, p.tr("목록이 가득 참", "List is full"), 0.03);
        }
    }
}
impl Thing for Slips {
    fn step(&mut self, c: &mut Cx) -> bool {
        if let Some(slip) = c.desk.write.take() {
            self.begin(c, slip);
        }
        let mut draw = self.idle(c);
        if self.edit.is_some() {
            return self.typing(c) | draw;
        }
        let (k, a) = (c.hand.keys.down, c.hand.keys.again);
        if !self.codes.is_empty() {
            let way = a.has(Keys::RIGHT) as i32 - a.has(Keys::LEFT) as i32;
            if way != 0 {
                self.code = (self.code as i32 + way).rem_euclid(self.codes.len() as i32) as usize;
                c.noise(Sound::Paper);
                draw = true;
            }
            if k.has(Keys::A) || c.hand.finger.phase == Phase::Down && c.hand.finger.at.1 < kit::WORK.h {
                self.codes.clear();
                c.noise(Sound::Paper);
                draw = true;
            }
            return draw;
        }
        let (large, count, lines) = (c.large(), self.count(c.desk), self.lines(c.desk));
        let end = self.end(c.desk, large);
        let (moves, pushed) = self.rows.step(&c.hand.finger, LIST, end, c.m.dt);
        draw |= moves;
        if pushed {
            self.press.forget();
        }
        let mut press = self.press;
        // the first tab and the boxes lie on the right where one reads from there
        let right = c.m.model.words().tongue.from_right();
        let across = |(x, y): (f32, f32)| (if right { 320.0 - x } else { x }, y);
        let did = press.step(&c.hand.finger, |at| self.hit(across(at), large, count, lines));
        self.press = press;
        draw |= did != Did::Nothing;
        match did {
            Did::Down(On::Tab(w)) if w != self.which => self.turn(c, w),
            Did::Tap(On::Row(i)) => self.write(c, i),
            Did::Tap(On::Box(i)) => {
                self.row.set(Some(i));
                tick(c, i);
            }
            Did::Long(On::Row(i)) if i < count => {
                self.row.set(Some(i));
                self.choices(c);
            }
            _ => {}
        }
        let down = a.has(Keys::DOWN) as i32 - a.has(Keys::UP) as i32;
        if down != 0 && lines > 0 {
            let to = self.row.one.map_or(0, |r| (r as i32 + down).clamp(0, lines as i32 - 1) as usize);
            if self.row.set(Some(to)) {
                c.noise(Sound::Pencil);
            }
            let high = Slips::high(large);
            self.rows.roll.see(to as f32 * high, (to + 1) as f32 * high + 12.0, LIST.h, end);
            draw = true;
        }
        if k.has(Keys::X) || a.has(Keys::LEFT) || a.has(Keys::RIGHT) {
            self.turn(c, if self.which == Which::Todo { Which::Days } else { Which::Todo });
            draw = true;
        }
        if k.has(Keys::A) {
            match self.row.one {
                Some(i) if self.which == Which::Todo && i < count => tick(c, i),
                one => self.write(c, one.unwrap_or(count)),
            }
            draw = true;
        }
        if k.has(Keys::Y) {
            self.choices(c);
            draw = true;
        }
        draw | self.press.moves(c.m.dt)
    }
    fn picked(&mut self, c: &mut Cx, choice: usize) {
        let count = self.count(c.desk);
        let row = self.row.one.filter(|&r| r < count);
        match (choice, row) {
            (0, r) => self.write(c, r.unwrap_or(count)),
            (1, Some(at)) => {
                let item = c.desk.lists.items(self.which)[at].clone();
                Slips::carry(c, Carried { which: self.which, at: Some(at), item, back: page::TODO });
            }
            (2, Some(at)) => {
                if self.which == Which::Days {
                    let mut item = c.desk.lists.items(self.which)[at].clone();
                    item.yearly = !item.yearly;
                    _ = c.desk.lists.set(self.which, Some(at), &item);
                } else {
                    _ = c.desk.lists.sweep();
                    self.row.set(None);
                }
            }
            (2, None) => _ = c.desk.lists.sweep(),
            (3, Some(at)) => {
                _ = c.desk.lists.remove(self.which, at);
                self.row.set(None);
                c.noise(Sound::Paper);
            }
            (4, _) => _ = c.desk.lists.undo(),
            (5, _) => self.send(c),
            (6, _) => c.desk.want = Some(Want::Page(page::QR, Given::Choose)),
            _ => {}
        }
    }
    fn back(&mut self, c: &mut Cx) -> bool {
        if self.edit.is_some() {
            self.done(c);
            return true;
        }
        if !self.codes.is_empty() {
            self.codes.clear();
            return true;
        }
        self.row.one.is_some() && {
            self.row.set(None);
            true
        }
    }
    fn rest(&self) -> u32 {
        // the cursor
        if self.edit.is_some() {
            100
        } else {
            u32::MAX
        }
    }
    fn holds(&self) -> bool {
        self.edit.is_some()
    }
    fn idle(&mut self, c: &mut Cx) -> bool {
        let today = c.today();
        let of = Some((c.desk.lists.stamp, today));
        let mut draw = false;
        if self.of != of {
            let first = self.of.is_none();
            self.of = of;
            // one that was ticked falls from where it hung
            if !first {
                for n in 0..self.hung.len() {
                    let (w, i) = self.hung[n];
                    if let Some(item) = c.desk.lists.items(w).get(i).filter(|i| w == Which::Todo && i.done) {
                        self.falls = Some((item.clone(), self.place(n), 0.0));
                        c.sound(&snd::FALL, 160.0, 0.6);
                    }
                }
            }
            self.hang(c.desk, &today);
            draw = true;
        }
        if let Some(f) = &mut self.falls {
            draw = true;
            if !kit::toward(&mut f.2, 1.0, c.m.dt, FALL) {
                self.falls = None;
            }
        }
        draw | kit::toward(&mut self.comes, 0.0, c.m.dt, 0.26) | self.row.moves(c.m.dt)
    }
    fn top(&mut self, p: &mut Pen, desk: &Shared) {
        p.l.sprite(&pic::BOARD, 5.0, 6.0, Rgba::WHITE, 0.0);
        if let Some(e) = &self.edit {
            Slips::large_slip(p, e);
        } else if self.codes.is_empty() {
            self.board(p, desk);
        } else {
            self.signs(p);
        }
    }
    fn bottom(&mut self, p: &mut Pen, desk: &Shared) {
        if self.edit.is_some() {
            self.keys(p);
        } else {
            p.turned(320.0, |p| self.list(p, desk));
        }
    }
    fn edge(&self, p: &mut Pen) {
        kit::paper(p, LIST, Stock::Cream, Ruling::Plain, 0.0);
    }
    fn leave(&mut self, desk: &mut Shared) {
        // it goes on the list as far as it is written, and the keys stay
        if let Some(e) = &mut self.edit {
            Slips::written(&desk.lists, e);
            keep(desk, &mut e.slip);
        }
    }
    fn given(&mut self, _: &Given) {
        self.press = Press::default();
    }
}
impl Slips {
    fn turn(&mut self, c: &mut Cx, w: Which) {
        self.which = w;
        self.row.set(None);
        self.rows.roll.go(0.0);
        c.noise(Sound::Paper);
    }
    fn choices(&mut self, c: &mut Cx) {
        let items = c.desk.lists.items(self.which);
        let item = self.row.one.and_then(|r| items.get(r));
        let some = item.is_some();
        let todo = self.which == Which::Todo;
        let mut choices = vec![
            Choice::new(if some { c.tr("고치기", "Edit") } else { c.tr("새로 쓰기", "New entry") })
                .off(!some && !c.desk.lists.has_room(self.which)),
            Choice::new(c.tr("날짜", "Date")).off(!some),
            if todo {
                // tr: takes the things that are done off the list
                Choice::new(c.tr("끝난 것 떼기", "Clear done")).off(!items.iter().any(|i| i.done))
            } else {
                Choice::new(c.tr("해마다", "Every year")).on(item.is_some_and(|i| i.yearly)).off(!some)
            },
            Choice::new(c.tr("지우기", "Delete")).off(!some),
            Choice::new(c.tr("되돌리기", "Undo")).off(!c.desk.lists.can_undo()),
            // tr: the list becomes a QR code for a phone
            Choice::new(c.tr("QR로 보내기", "Send as QR")).off(!items.iter().any(|i| !i.done)),
        ];
        if crate::MADE.contains(&page::QR) {
            // tr: takes a list from a QR code
            choices.push(Choice::new(c.tr("QR에서 받기", "Scan a QR code")));
        }
        c.desk.sheet = Some(Sheet::new(Rect::new(140.0, 20.0, 40.0, 20.0), choices));
        c.noise(Sound::Clip);
    }
}
