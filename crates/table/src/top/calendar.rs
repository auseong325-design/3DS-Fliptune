// SPDX-License-Identifier: GPL-3.0-only
//! The calendar on the wall above, with everything that was made on a day stuck on it. Below: the week, and what is on that day.
use super::{date, lists::Which, ruled, slips::wrap, Carried, Cx, Rows, Shared, Thing};
use crate::{
    art::{top as pic, top_snd as snd},
    kit::{self, Choice, Chosen, Did, Keys, Pen, Press, Ruling, Sheet, Sound, Stock},
    made, page,
};
use alloc::{format, string::String, vec, vec::Vec};
use ft_base::Date;
use ft_draw::{Align, Font, Rect, Rgba, Sprite};
use ft_drawer::{days::Item, store::Kind};
use ft_text::tongue::Tongue;
use ft_view::{
    input::Phase,
    toy::{Given, Want},
    words::{Pair, Words},
};

pub const DAYS: [&Sprite; 10] = [
    &pic::DAY0,
    &pic::DAY1,
    &pic::DAY2,
    &pic::DAY3,
    &pic::DAY4,
    &pic::DAY5,
    &pic::DAY6,
    &pic::DAY7,
    &pic::DAY8,
    &pic::DAY9,
];
/// The same for the month above
const DATES: [&Sprite; 10] = [
    &pic::DATE0,
    &pic::DATE1,
    &pic::DATE2,
    &pic::DATE3,
    &pic::DATE4,
    &pic::DATE5,
    &pic::DATE6,
    &pic::DATE7,
    &pic::DATE8,
    &pic::DATE9,
];
const MONTHS: [&Sprite; 12] = [
    &pic::DATE_M0,
    &pic::DATE_M1,
    &pic::DATE_M2,
    &pic::DATE_M3,
    &pic::DATE_M4,
    &pic::DATE_M5,
    &pic::DATE_M6,
    &pic::DATE_M7,
    &pic::DATE_M8,
    &pic::DATE_M9,
    &pic::DATE_M10,
    &pic::DATE_M11,
];
const STICKERS: [&Sprite; 9] =
    [&pic::STAR, &pic::MEMO, &pic::STICKY, &pic::PAINT, &pic::DIARY, &pic::FLIP, &pic::VOICE, &pic::PHOTO, &pic::FILE];
const TODO: u16 = 1 << 9;
/// A public holiday
const FREE: u16 = 1 << 10;
/// The month above: the sheet, its red head, the row of weekdays
const PAGE: Rect = Rect::new(53.0, 26.0, 294.0, 192.0);
const HEAD: f32 = 36.0;
const WEEKDAYS: f32 = 14.0;
/// The hinge of the rings
const HINGE: f32 = 30.0;
/// Seconds for a page to go over the rings
const TURN: f32 = 0.42;
/// The week and the sheet below
const WEEK: Rect = Rect::new(24.0, 38.0, 272.0, 46.0);
const LIST: Rect = Rect::new(24.0, 91.0, 272.0, 113.0);
const PREV: Rect = Rect::new(24.0, 4.0, 48.0, 28.0);
const NEXT: Rect = Rect::new(248.0, 4.0, 48.0, 28.0);
const PUT: Rect = Rect::new(168.0, 162.0, 120.0, 28.0);
const NONE: Rect = Rect::new(32.0, 162.0, 120.0, 28.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    Prev,
    Next,
    Day(u8),
    Row(usize),
    Box(usize),
    Put,
    None,
}
struct Made {
    page: u8,
    kind: Kind,
    path: String,
}
enum What {
    Holiday,
    /// Something of one of the lists
    Item(Which, usize),
    Made(Made),
    Wait,
    Failed,
    New,
}
struct Row {
    what: What,
    text: String,
    aside: String,
}
type Marks = [u16; 32];
#[derive(Default)]
pub struct Calendar {
    press: Press<On>,
    rows: Vec<Row>,
    /// For which day the rows are, and which state of the lists
    of: Option<(Date, Date, u32, &'static str)>,
    marks: Marks,
    holidays: date::Holidays,
    row: Chosen<usize>,
    list: Rows,
    day: Chosen<u32>,
    /// The week follows the pen: so far beside its place
    week: f32,
    swipe: bool,
    /// The month above, and the one that goes over the rings: how far, and whether it goes away
    month: (u16, u8),
    turn: Option<((u16, u8), Marks, f32, bool)>,
    today: Date,
}
/// The day with which the week of this one begins
fn week_of(d: &Date, w: &Words) -> Date {
    date::later(d, -(w.tongue.column(d.weekday()) as i32))
}
/// Red on Sundays and holidays, blue on Saturdays, or what the language has for them
fn colour(t: &Tongue, d: &Date, free: bool) -> Rgba {
    if free {
        kit::RED
    } else {
        kit::day_ink(t, d.weekday(), kit::INK)
    }
}
fn key(d: &Date) -> u32 {
    d.days() as u32
}
impl Calendar {
    fn high(large: bool) -> f32 {
        if large {
            27.0
        } else {
            22.0
        }
    }
    fn end(&self, large: bool) -> f32 {
        (self.rows.len() as f32 * Calendar::high(large) + 8.0 - LIST.h).max(0.0)
    }
    /// `x` as it is in a language that is read from the left: the sheet below lies in the middle of the glass.
    fn hit(&self, (x, y): (f32, f32), large: bool, carried: Option<Which>) -> Option<On> {
        if PREV.has(x, y) {
            return Some(On::Prev);
        }
        if NEXT.has(x, y) {
            return Some(On::Next);
        }
        if WEEK.has(x, y) {
            return Some(On::Day((((x - WEEK.x) / WEEK.w * 7.0) as u8).min(6)));
        }
        if let Some(w) = carried {
            // a day to remember without a day is none
            let none = NONE.has(x, y) && w == Which::Todo;
            return if none { Some(On::None) } else { PUT.has(x, y).then_some(On::Put) };
        }
        if !LIST.has(x, y) {
            return None;
        }
        let i = ((y - LIST.y - 4.0 + self.list.roll.at) / Calendar::high(large)).max(0.0) as usize;
        let r = self.rows.get(i)?;
        Some(if matches!(r.what, What::Item(Which::Todo, _)) && x < LIST.x + 28.0 { On::Box(i) } else { On::Row(i) })
    }
    /// What lies on this day, and the marks of the month
    fn gather(&mut self, c: &Cx) {
        let (d, today) = (c.desk.day, c.today());
        let w = c.m.model.words();
        let (rows, l) = (&mut self.rows, &c.desk.lists);
        rows.clear();
        self.marks = [0; 32];
        self.holidays.look(d.year, w.korean || c.m.model.status().language == 1);
        for n in 1..=date::long(d.year, d.month) {
            self.marks[n as usize] = FREE * self.holidays.on(&date::day(d.year, d.month, n)).is_some() as u16;
        }
        if let Some(names) = self.holidays.on(&d) {
            rows.push(Row { what: What::Holiday, text: w.either(names).into(), aside: String::new() });
        }
        for w in [Which::Days, Which::Todo] {
            for (i, item) in l.items(w).iter().enumerate() {
                let Some(on) = item.date else { continue };
                let same_year = item.yearly || on.year == d.year;
                if same_year && on.month == d.month {
                    let day = on.day.min(date::long(d.year, d.month)) as usize;
                    self.marks[day] |= [TODO * !item.done as u16, 1][w as usize];
                    if day == d.day as usize {
                        let aside =
                            if w == Which::Days { date::until(&d, &today, c.m.model.words()) } else { String::new() };
                        rows.push(Row { what: What::Item(w, i), text: item.text.clone(), aside });
                    }
                }
            }
        }
        match l.notes(d.year, d.month) {
            // no card at all: that is said once
            Some(Err(_)) if !l.is_there(Which::Todo) => {}
            None => rows.push(Row { what: What::Wait, text: String::new(), aside: String::new() }),
            Some(Err(_)) => rows.push(Row {
                what: What::Failed,
                text: c.tr("카드를 읽을 수 없음", "Can't read the card").into(),
                aside: String::new(),
            }),
            Some(Ok(notes)) => {
                for n in notes {
                    self.marks[n.date.day as usize % 32] |= 1 << sticker(n.kind);
                    if n.date.day == d.day {
                        rows.push(Row {
                            text: name(n, w),
                            aside: format!("{}:{:02}", n.date.hour, n.date.min),
                            what: What::Made(Made { page: made::page_of(n), kind: n.kind, path: n.path() }),
                        });
                    }
                }
            }
        }
        if l.has_room(Which::Todo) {
            rows.push(Row { what: What::New, text: String::new(), aside: String::new() });
        }
        self.row.set(self.row.one.filter(|&r| r < rows.len()));
    }
    fn go(&mut self, c: &mut Cx, d: Date) {
        if !(date::FIRST..=date::LAST).contains(&d.year) || d == c.desk.day {
            return;
        }
        let w = c.m.model.words();
        let other = week_of(&d, w) != week_of(&c.desk.day, w);
        c.desk.day = d;
        self.row.set(None);
        self.list.roll.go(0.0);
        c.noise(if other { Sound::Paper } else { Sound::Pencil });
    }
    fn open(&mut self, c: &mut Cx, i: usize) {
        let day = c.desk.day;
        match self.rows.get(i).map(|r| &r.what) {
            Some(What::New) => self.write(c, Which::Todo),
            Some(What::Item(w, n)) => {
                let (which, at) = (*w, *n);
                let Some(item) = c.desk.lists.items(which).get(at).cloned() else { return };
                c.desk.write = Some(Carried { which, at: Some(at), item, back: page::CALENDAR });
                c.desk.go = Some(page::TODO);
            }
            Some(What::Made(m)) => {
                c.desk.want = Some(Want::Page(m.page, Given::File(m.path.clone())));
                c.noise(Sound::Paper);
            }
            Some(What::Failed) => c.desk.lists.look_again(),
            _ => c.desk.day = day,
        }
    }
    fn write(&mut self, c: &mut Cx, which: Which) {
        if !c.desk.lists.has_room(which) {
            return;
        }
        let item = Item { text: String::new(), date: Some(c.desk.day), yearly: which == Which::Days, done: false };
        c.desk.write = Some(Carried { which, at: None, item, back: page::CALENDAR });
        c.desk.go = Some(page::TODO);
    }
    fn tick(&mut self, c: &mut Cx, i: usize) {
        if let Some(What::Item(Which::Todo, n)) = self.rows.get(i).map(|r| &r.what) {
            super::slips::tick(c, *n);
        }
    }
    /// The slip that was brought here gets this day, or none, and goes back.
    fn put(&mut self, c: &mut Cx, day: Option<Date>) {
        let Some(mut s) = c.desk.carried.take() else { return };
        s.item.date = day;
        c.noise(Sound::Stamp);
        if s.item.text.trim().is_empty() || c.desk.lists.set(s.which, s.at, &s.item).is_err() {
            c.desk.carried = Some(s);
            c.desk.take_back();
        } else if s.back != page::CALENDAR {
            c.desk.go = Some(s.back);
        }
    }
    fn month(p: &mut Pen, (year, month): (u16, u8), marks: &Marks, today: &Date, chosen: Option<(u8, f32)>) {
        let r = PAGE;
        kit::paper(p, r, Stock::White, Ruling::Plain, 0.0);
        p.l.rect(Rect::new(r.x, r.y, r.w, HEAD), Rgba::hex(0xB23A2E), 0.0);
        let cream = Rgba::hex(0xFBF3E4);
        let head = r.y + 17.0;
        // left and right change places, but a number goes on from left to right
        let right = p.from_right();
        let figures = |mut all: Vec<usize>| {
            if right {
                all.reverse();
            }
            all.into_iter().enumerate().map(|(i, n)| (i as f32, n))
        };
        p.turn(2.0 * r.x + r.w);
        for (i, n) in figures([1000, 100, 10, 1].map(|unit| (year / unit % 10) as usize).into()) {
            let x = r.x + r.w - 48.0 + i * 9.0;
            p.l.sprite(DATES[n], x, head, cream, 0.0);
        }
        if p.words.korean {
            let mut x = r.x + 10.0;
            for n in [month / 10, month % 10].into_iter().skip((month < 10) as usize) {
                p.l.sprite(DATES[n as usize], x, head, cream, 0.0);
                x += 9.0;
            }
            p.l.sprite(&pic::DATE_WOL, x + 1.0, head, cream, 0.0);
        } else if p.words.is_drawn() {
            p.l.sprite(MONTHS[month.clamp(1, 12) as usize - 1], r.x + 9.0, head, cream, 0.0);
        } else {
            let name = p.words.months[month.clamp(1, 12) as usize - 1];
            // under the rings, on the line of the year
            let line = Rect::new(r.x + 9.0, r.y + 13.0, r.w - 62.0, HEAD - 13.0);
            p.t.label(p.l, Font::Bold, line, Align::Left, cream, name);
        }
        let wide = r.w / 7.0;
        let from = r.y + HEAD;
        let column = |day: u8| p.words.tongue.column(day) as usize;
        for (day, name) in (0..7).zip(p.words.days_letter) {
            let c = kit::day_ink(p.words.tongue, day, kit::FAINT);
            // one letter over the numbers, as they are printed on such sheets
            let over = Rect::new(r.x + column(day) as f32 * wide - 2.0, from + 1.0, 28.0, WEEKDAYS);
            p.t.label(p.l, Font::Bold, over, Align::Middle, c, name);
        }
        let first = date::day(year, month, 1);
        let lead = column(first.weekday());
        let count = date::long(year, month) as usize;
        let high = libm::floorf((r.h - HEAD - WEEKDAYS - 3.0) / (lead + count).div_ceil(7) as f32);
        let place = |d: usize| {
            let (col, row) = ((lead + d - 1) % 7, (lead + d - 1) / 7);
            let x = libm::roundf(r.x + col as f32 * wide);
            Rect::new(x, from + WEEKDAYS + row as f32 * high, libm::floorf(wide), high)
        };
        let number = |at: Rect| Rect::new(at.x + 2.0, at.y + 1.0, 20.0, high - 1.0);
        for row in 1..(lead + count).div_ceil(7) {
            let y = from + WEEKDAYS + row as f32 * high;
            p.l.rect(Rect::new(r.x + 4.0, y, r.w - 8.0, 1.0), Rgba::hex(0x9C8F78).fade(0.28), 0.0);
        }
        if (year, month) == (today.year, today.month) {
            let (s, (x, y)) = (&pic::TODAY, place(today.day as usize).middle());
            let (x, y) = (x - s.w as f32 / 2.0, y - s.h as f32 / 2.0);
            p.l.sprite(s, libm::roundf(x), libm::roundf(y), Rgba::WHITE, 0.0);
        }
        // one kind of picture after the other: the fewer changes, the sooner it is drawn
        let up = libm::floorf((high - 15.0) / 2.0);
        for (d, mark) in marks.iter().enumerate().take(count + 1).skip(1) {
            let (at, c) = (place(d), colour(p.words.tongue, &date::day(year, month, d as u8), mark & FREE != 0));
            let two = d >= 10;
            let x = at.x + if two { 3.0 } else { 7.0 };
            for (i, n) in figures(if two { vec![d / 10, d % 10] } else { vec![d] }) {
                p.l.sprite(DATES[n], x + i * 9.0, at.y + up, c, 0.0);
            }
        }
        for d in (1..=count).filter(|&d| marks[d] & (TODO - 1) != 0) {
            // two of them have room before the next number, one half over the other; the sheet below has all
            let mut kinds = (0..9).filter(|i| marks[d] & 1 << i != 0);
            let (first, second) = (kinds.next(), kinds.next());
            let (x, y) = (place(d).x + 22.0, place(d).y + libm::floorf((high - 16.0) / 2.0));
            let two = second.is_some() as u8 as f32;
            for (k, dx, dy) in [(second, 4.0, -2.0), (first, -two, 2.0 * two)] {
                k.into_iter().for_each(|k: usize| p.l.sprite(STICKERS[k], x + dx, y + dy, Rgba::WHITE, 0.0));
            }
        }
        // a day on which something is still to be done is underlined
        for d in (1..=count).filter(|&d| marks[d] & TODO != 0) {
            let (at, y) = (place(d), up + 16.5);
            kit::stroke(p, (at.x + 3.0, at.y + y), (at.x + 22.0, at.y + y - 0.5), d as u32, 1.0, kit::PENCIL);
        }
        if let Some((d, t)) = chosen {
            kit::circle(p, number(place(d as usize)).inset(-1.0), d as u32, t);
        }
        p.turn_back();
    }
    fn week(&self, p: &mut Pen, first: Date, dx: f32, chosen: &Date) {
        let wide = WEEK.w / 7.0;
        let days = (0..7u8).map(|i| (date::later(&first, i as i32), WEEK.x + dx + i as f32 * wide));
        let days = days.filter(|d| (date::FIRST..=date::LAST).contains(&d.0.year));
        let ink = |d: &Date| {
            colour(p.words.tongue, d, self.holidays.on(d).is_some()).fade(if d.month == chosen.month {
                1.0
            } else {
                0.45
            })
        };
        // where the names would touch each other, all of them are small
        let touch = p.from_right() && p.words.days.iter().any(|s| p.t.width(Font::Bold, s) as f32 > wide - 3.0);
        let font = if touch { Font::Small } else { Font::Bold };
        for (d, x) in days.clone() {
            let name = p.words.days[d.weekday() as usize];
            p.t.label(p.l, font, Rect::new(x, WEEK.y + 2.0, wide, 12.0), Align::Middle, ink(&d), name);
        }
        for (d, x) in days.clone() {
            let two = d.day >= 10;
            let mut at = libm::roundf(x + wide / 2.0 - if two { 13.0 } else { 7.0 });
            let mut figures = [d.day / 10, d.day % 10];
            if two && p.from_right() {
                figures.reverse();
            }
            for n in figures.into_iter().skip(!two as usize) {
                p.l.sprite(DAYS[n as usize], at, WEEK.y + 17.0, ink(&d), 0.0);
                at += 12.0;
            }
        }
        for (d, x) in days {
            let round = self.day.round(key(&d));
            if round > 0.0 {
                kit::circle(p, Rect::new(x + 2.0, WEEK.y + 14.0, wide - 4.0, 28.0), key(&d), round);
            }
        }
    }
    fn sheet(&self, p: &mut Pen, desk: &Shared) {
        kit::paper(p, LIST, Stock::Cream, Ruling::Plain, 0.0);
        if let Some(s) = &desk.carried {
            let on = kit::askew(p, (160.0, 126.0), (232.0, 52.0), -0.02, Stock::White, Ruling::Plain, 0.0);
            let text = if s.item.text.is_empty() { "…" } else { &s.item.text };
            let lines = wrap(p.t, Font::Pen, text, 208.0, 2);
            let up = lines.len() as f32 * 10.0 + 2.0;
            for (i, line) in lines.into_iter().enumerate() {
                let line = &kit::fitting(p.t, Font::Pen, &line, 214.0);
                let w = p.t.width(Font::Pen, line) as f32;
                p.hand(on.at(-w / 2.0, i as f32 * 20.0 - up), -0.02, 216.0, kit::INK, line);
            }
            let names = (p.tr("날짜 없이", "No date"), p.tr("이날로", "This day"));
            if s.which == Which::Todo {
                kit::button(p, NONE, names.0, self.press.feel(On::None));
            }
            kit::button(p, PUT, names.1, self.press.feel(On::Put));
            return;
        }
        let (high, f) = (Calendar::high(p.large), p.font());
        p.l.clip(Some(LIST.inset(1.0)));
        let line = |y: f32| Rect::new(LIST.x + 30.0, y, LIST.w - 40.0, high - 1.0);
        let room = |p: &Pen, r: &Row| LIST.w - 46.0 - p.t.width(Font::Small, &r.aside) as f32;
        // all lines, all stickers, all words of a size: the fewer changes, the sooner it is drawn
        let rows = self.rows.iter().enumerate().map(|(i, r)| {
            let y = libm::roundf(LIST.y + 4.0 + i as f32 * high - self.list.roll.at);
            (i, r, y, (LIST.x + 9.0, y + libm::floorf(high / 2.0) - 9.0))
        });
        let rows = rows.filter(|r| r.2 + high >= LIST.y && r.2 <= LIST.y + LIST.h);
        ruled(p, LIST, high, 4.0 - self.list.roll.at);
        for (_, r, _, at) in rows.clone() {
            let s = match &r.what {
                What::Item(Which::Days, _) => &pic::STAR,
                What::Made(m) => STICKERS[sticker(m.kind)],
                _ => continue,
            };
            p.l.sprite(s, at.0, at.1, Rgba::WHITE, 0.0);
        }
        let done = |r: &Row| match r.what {
            What::Item(Which::Todo, n) => desk.lists.items(Which::Todo).get(n).is_some_and(|i| i.done),
            _ => false,
        };
        for (_, r, _, at) in rows.clone() {
            if matches!(r.what, What::New | What::Item(Which::Todo, _)) {
                kit::tick_box(p, (at.0 + 3.0, at.1 + 4.0), done(r));
            }
        }
        for (_, r, y, _) in rows.clone() {
            p.t.label(p.l, Font::Small, line(y), Align::Right, kit::FAINT, &r.aside);
        }
        for (_, r, y, _) in rows.clone() {
            let ink = match r.what {
                What::Holiday | What::Failed => kit::RED,
                _ if done(r) => kit::FAINT,
                _ => kit::INK,
            };
            let text = kit::fitting(p.t, f, &r.text, room(p, r));
            p.t.label(p.l, f, line(y), Align::Left, ink, &text);
        }
        for (i, r, y, _) in rows {
            if matches!(r.what, What::New) && self.press.feel(On::Row(i)).down {
                p.l.rect(Rect::new(LIST.x + 30.0, y + high - 6.0, 60.0, 1.0), kit::PENCIL, 0.0);
            }
            let round = self.row.round(i);
            if round > 0.0 {
                let w = (p.t.width(f, &r.text) as f32).min(room(p, r));
                let r = Rect::new(LIST.x + 4.0, y + 1.0, (w + 38.0).max(36.0), high - 3.0);
                kit::circle(p, r, i as u32, round);
            }
        }
        p.l.clip(None);
    }
}
fn sticker(k: Kind) -> usize {
    match k {
        Kind::Memo => 1,
        Kind::Sticky => 2,
        Kind::Paint => 3,
        Kind::Diary => 4,
        Kind::Flip => 5,
        Kind::Voice => 6,
        Kind::Photo => 7,
        Kind::File | Kind::Music => 8,
    }
}
/// The song it was made to, or what it is
fn name(n: &ft_drawer::store::Note, w: &Words) -> String {
    if !n.song.title.is_empty() {
        return n.song.title.clone();
    }
    w.say(match n.kind {
        // tr: a text one has written
        Kind::Memo => Pair("메모", "Note"),
        // tr: key: writes what is shown into the notes
        Kind::Sticky => Pair("쪽지", "Sticky note"),
        // tr: a picture that was drawn
        Kind::Paint => Pair("그림", "Drawing"),
        // tr: a page of a diary with a picture
        Kind::Diary => Pair("일기", "Diary"),
        // tr: small drawings that move when they are turned fast
        Kind::Flip => Pair("플립북", "Flipbook"),
        // tr: a recording of a voice
        Kind::Voice => Pair("음성", "Voice"),
        Kind::Photo => Pair("사진", "Photo"),
        Kind::File | Kind::Music => return n.from.rsplit('/').next().unwrap_or("").into(),
    })
    .into()
}
impl Thing for Calendar {
    fn step(&mut self, c: &mut Cx) -> bool {
        let mut draw = self.idle(c);
        let (large, slip) = (c.large(), c.desk.carried.as_ref().map(|s| s.which));
        // the first day lies on the right where one reads from there, and so does everything else
        let right = c.m.model.words().tongue.from_right();
        let side = if right { -1.0 } else { 1.0 };
        let carried = slip.is_some();
        let (end, dt, f) = (self.end(large), c.m.dt, c.hand.finger);
        // the week goes with the pen
        if f.phase == Phase::Down {
            self.swipe = false;
        }
        if f.phase == Phase::Held && WEEK.has(f.from.0, f.from.1) {
            let dx = side * (f.at.0 - f.from.0);
            if !self.swipe && dx.abs() > 6.0 {
                self.swipe = true;
                self.press.forget();
            }
            if self.swipe {
                self.week = dx.clamp(-WEEK.w, WEEK.w);
                draw = true;
            }
        }
        if f.phase == Phase::Up && core::mem::take(&mut self.swipe) {
            let far = self.week + side * f.speed().0 * 0.12;
            if far.abs() > 60.0 {
                let way = -far.signum() as i32;
                let to = date::later(&c.desk.day, way * 7);
                self.go(c, to);
                self.week += way as f32 * WEEK.w;
            }
        }
        if !self.swipe {
            draw |= kit::toward(&mut self.week, 0.0, dt * WEEK.w, 0.22);
        }
        if !carried {
            let (moves, pushed) = self.list.step(&f, LIST, end, dt);
            draw |= moves;
            if pushed {
                self.press.forget();
            }
        }
        let day = c.desk.day;
        let mut press = self.press;
        let did = press.step(&f, |(x, y)| self.hit((if right { 320.0 - x } else { x }, y), large, slip));
        self.press = press;
        draw |= did != Did::Nothing;
        match did {
            Did::Down(On::Prev | On::Next | On::Put | On::None) => c.noise(Sound::Rubber),
            Did::Tap(On::Prev) => self.go(c, date::months_later(&day, -1)),
            Did::Tap(On::Next) => self.go(c, date::months_later(&day, 1)),
            Did::Tap(On::Day(i)) => {
                let first = week_of(&day, c.m.model.words());
                self.go(c, date::later(&first, i as i32));
            }
            Did::Tap(On::Row(i)) => {
                self.row.set(Some(i));
                self.open(c, i);
            }
            Did::Tap(On::Box(i)) => self.tick(c, i),
            Did::Tap(On::Put) => self.put(c, Some(day)),
            Did::Tap(On::None) => self.put(c, None),
            _ => {}
        }
        let (k, a) = (c.hand.keys.down, c.hand.keys.again);
        let across = side as i32 * (a.has(Keys::RIGHT) as i32 - a.has(Keys::LEFT) as i32);
        let down = a.has(Keys::DOWN) as i32 - a.has(Keys::UP) as i32;
        if across != 0 {
            self.go(c, date::later(&day, across));
            draw = true;
        }
        if carried {
            if down != 0 {
                self.go(c, date::later(&day, down * 7));
            }
            if k.has(Keys::A) {
                self.press.push(On::Put);
                self.put(c, Some(day));
            }
            return draw | self.press.moves(dt) | (down != 0);
        }
        if down != 0 {
            let to = self.row.one.map_or(if down > 0 { 0 } else { -1 }, |r| r as i32 + down);
            let to = (to >= 0).then_some((to as usize).min(self.rows.len().saturating_sub(1)));
            self.row.set(to);
            let (r, high) = (to.unwrap_or(0) as f32, Calendar::high(large));
            self.list.roll.see(r * high, (r + 1.0) * high + 8.0, LIST.h, end);
            c.noise(Sound::Pencil);
            draw = true;
        }
        if k.has(Keys::A) {
            match self.row.one {
                Some(i) if matches!(self.rows.get(i), Some(Row { what: What::Item(Which::Todo, _), .. })) => {
                    self.tick(c, i)
                }
                Some(i) => self.open(c, i),
                None => self.write(c, Which::Todo),
            }
            draw = true;
        }
        if k.has(Keys::X) {
            let today = c.today();
            self.go(c, today);
            draw = true;
        }
        if k.has(Keys::Y) {
            let choices = vec![
                Choice::new(c.tr("오늘", "Today")).off(day == c.today()),
                Choice::new(c.tr("이전 달", "Previous month")),
                Choice::new(c.tr("다음 달", "Next month")),
                Choice::new(c.tr("이날 할 일", "To-do for this day")).off(!c.desk.lists.has_room(Which::Todo)),
                // tr: a day that comes back every year, such as a birthday
                Choice::new(c.tr("이날 기념일", "Special day")).off(!c.desk.lists.has_room(Which::Days)),
                Choice::new(c.tr("되돌리기", "Undo")).off(!c.desk.lists.can_undo()),
            ];
            c.desk.sheet = Some(Sheet::new(Rect::new(140.0, 40.0, 40.0, 44.0), choices));
            c.noise(Sound::Clip);
            draw = true;
        }
        draw | self.press.moves(dt)
    }
    fn picked(&mut self, c: &mut Cx, choice: usize) {
        let day = c.desk.day;
        match choice {
            0 => {
                let today = c.today();
                self.go(c, today)
            }
            1 | 2 => self.go(c, date::months_later(&day, choice as i32 * 2 - 3)),
            3 => self.write(c, Which::Todo),
            4 => self.write(c, Which::Days),
            _ => _ = c.desk.lists.undo(),
        }
    }
    fn back(&mut self, c: &mut Cx) -> bool {
        if c.desk.take_back() {
            return true;
        }
        self.row.one.is_some() && {
            self.row.set(None);
            true
        }
    }
    fn idle(&mut self, c: &mut Cx) -> bool {
        let day = c.desk.day;
        self.today = c.today();
        let of = Some((day, self.today, c.desk.lists.stamp, c.m.model.words().tongue.code));
        let mut draw = false;
        if self.of != of {
            let was = (core::mem::replace(&mut self.month, (day.year, day.month)), self.marks);
            self.of = of;
            self.gather(c);
            if was.0 != self.month && was.0 .0 > 0 {
                let on = self.month > was.0;
                // one that comes back shows the month that is there now
                self.turn = Some(if on { (was.0, was.1, 0.0, true) } else { (was.0, was.1, 0.0, false) });
                c.sound(&snd::PAGE, 160.0, 0.8);
            }
            draw = true;
        }
        self.day.set(Some(key(&day)));
        if let Some(t) = &mut self.turn {
            draw = true;
            if !kit::toward(&mut t.2, 1.0, c.m.dt, TURN) {
                self.turn = None;
            }
        }
        draw | self.day.moves(c.m.dt) | self.row.moves(c.m.dt)
    }
    fn top(&mut self, p: &mut Pen, desk: &Shared) {
        p.l.sprite(&pic::CALENDAR, 36.0, 8.0, Rgba::WHITE, 0.0);
        // the block of the months to come
        for i in [4.0, 2.0] {
            p.l.rect(Rect::new(PAGE.x + 1.0, PAGE.y + PAGE.h, PAGE.w - 2.0, i / 2.0 + 0.5), Rgba::hex(0xCFC6B4), 0.0);
        }
        let chosen = Some((desk.day.day, self.day.round(key(&desk.day))));
        let turn = self.turn.as_ref();
        // going back, the month of before lies there until the other one has come down on it
        match turn {
            Some((was, marks, _, false)) => Calendar::month(p, *was, marks, &self.today, None),
            _ => Calendar::month(p, self.month, &self.marks, &self.today, chosen),
        }
        if let Some((was, marks, t, away)) = turn {
            let t = kit::ease(*t);
            let up = if *away { t } else { 1.0 - t };
            // after the upright it goes on behind the board
            let (sin, cos) = ft_draw::mat::sin_cos(up * core::f32::consts::FRAC_PI_2 * 1.15);
            if cos > 0.02 {
                let v = p.l.verts.len();
                let shade = PAGE.y + PAGE.h * cos;
                p.l.rect(
                    Rect::new(PAGE.x + 2.0, HINGE, PAGE.w - 4.0, (shade - HINGE + 14.0 * sin).max(0.0)),
                    kit::SHADE.fade(0.25 * sin),
                    0.0,
                );
                let from = p.l.verts.len().max(v);
                if *away {
                    Calendar::month(p, *was, marks, &self.today, None);
                } else {
                    Calendar::month(p, self.month, &self.marks, &self.today, chosen);
                }
                p.l.rect(PAGE, Rgba::hex(0x2A2018).fade(0.30 * sin), 0.0);
                for v in &mut p.l.verts[from..] {
                    let (x, y) = (v.x as f32 / 16.0, v.y as f32 / 16.0);
                    let far = (y - HINGE).max(0.0);
                    let near = 1.0 + far * sin / 900.0;
                    v.x = ((200.0 + (x - 200.0) * near) * 16.0) as i16;
                    v.y = ((HINGE + (y - HINGE) * cos * near) * 16.0) as i16;
                }
            }
        }
        p.l.sprite(&pic::RINGS, 51.0, HINGE - 9.0, Rgba::WHITE, 0.0);
    }
    fn bottom(&mut self, p: &mut Pen, desk: &Shared) {
        let d = desk.day;
        p.turn(320.0);
        let month = |by| p.words.months_short[(date::months_later(&d, by).month - 1) as usize];
        let names = [month(-1), month(1)];
        // both in one size
        p.t.beside = [(names[0], 0.0), (names[1], 0.0), ("", 0.0), ("", 0.0)];
        for ((at, on), name) in [(PREV, On::Prev), (NEXT, On::Next)].into_iter().zip(names) {
            kit::button(p, at, name, self.press.feel(on));
        }
        p.t.beside = Default::default();
        let name = p.words.day_of_week(&d);
        kit::label(p, (160.0, 18.0), 160.0, &name, -0.01);
        kit::paper(p, WEEK, Stock::White, Ruling::Plain, 0.0);
        p.l.clip(Some(WEEK));
        let first = week_of(&d, p.words);
        for by in -1..=1 {
            let dx = libm::roundf(self.week) + by as f32 * WEEK.w;
            if dx.abs() < WEEK.w {
                self.week(p, date::later(&first, by * 7), dx, &d);
            }
        }
        p.l.clip(None);
        self.sheet(p, desk);
        p.turn_back();
        if desk.carried.is_none() {
            desk.wrong(p);
        }
    }
    fn edge(&self, p: &mut Pen) {
        kit::paper(p, WEEK, Stock::White, Ruling::Plain, 0.0);
        kit::paper(p, LIST, Stock::Cream, Ruling::Plain, 0.0);
    }
}
