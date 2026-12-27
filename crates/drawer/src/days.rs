// SPDX-License-Identifier: MIT
//! Calendar and to-do lists. Preserve comments, blank lines and unedited text.
use super::*;
use core::ops::Range;
use store::Place;
use transaction::{recover, Tx};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub text: String,
    pub date: Option<Date>,
    pub yearly: bool,
    pub done: bool,
}
#[derive(Debug)]
pub struct List {
    raw: String,
    rows: Vec<Range<usize>>,
    todo: bool,
    today: Date,
}
fn valid(d: Date) -> bool {
    (1900..=2199).contains(&d.year) && Date::from_seconds(d.seconds()) == d
}
fn number(s: &mut &str, n: usize) -> Option<u16> {
    let k = s.bytes().take(n).take_while(u8::is_ascii_digit).count();
    let v = s[..k].parse().ok()?;
    *s = &s[k..];
    Some(v)
}
fn sep(s: &mut &str, ko: char) -> Option<char> {
    let c = s.chars().next()?;
    if !matches!(c, '-' | '.' | '/') && c != ko {
        return None;
    }
    *s = s[c.len_utf8()..].trim_start();
    Some(c)
}
fn date(s: &str, todo: bool, today: Date) -> Option<(Date, bool, &str)> {
    let mut t = s;
    let first = number(&mut t, 4)?;
    let annual = first < 1900;
    let (year, month) = if annual {
        (today.year, first)
    } else {
        sep(&mut t, '년')?;
        (first, number(&mut t, 2)?)
    };
    let sep = sep(&mut t, '월')?;
    if annual && (sep == '.' || (todo && sep == '-')) {
        return None;
    }
    let day = number(&mut t, 2)?;
    if sep == '월' {
        t = t.strip_prefix('일')?
    }
    if sep == '.' {
        t = t.strip_prefix('.').unwrap_or(t)
    }
    if !t.is_empty() && !t.starts_with([':', ',', ' ', '\t']) {
        return None;
    }
    let mut d = Date { year, month: month as u8, day: day as u8, ..Date::default() };
    if annual {
        if month > 12 || !valid(Date { year: 2000, ..d }) {
            return None;
        }
        for y in [year, year.saturating_add(1)] {
            d.year = y;
            d.day = day as u8;
            if d.month == 2 && d.day == 29 && !valid(d) {
                d.day = 28
            }
            if d.days() >= today.days() - if todo { 180 } else { 0 } {
                break;
            }
        }
    }
    valid(d).then_some((d, annual && !todo, t.trim_start_matches([':', ',']).trim_start()))
}
fn parse(line: &str, todo: bool, today: Date) -> Option<Item> {
    let mut s = line.trim();
    if s.starts_with("- ") || s.starts_with("* ") {
        s = s[2..].trim_start()
    }
    let mut done = false;
    if todo {
        if let Some(t) = s.strip_prefix("[]") {
            s = t.trim_start()
        } else if let [b'[', c, b']', ..] = s.as_bytes() {
            if b" xXvV*oO".contains(c) {
                done = *c != b' ';
                s = s[3..].trim_start()
            }
        }
    }
    if s.is_empty() {
        return None;
    }
    if let Some((day, yearly, text)) = date(s, todo, today) {
        Some(Item { text: text.into(), date: Some(day), yearly, done })
    } else {
        todo.then(|| Item { text: s.into(), date: None, yearly: false, done })
    }
}
fn file(todo: bool) -> &'static str {
    if todo {
        "Todo.txt"
    } else {
        "Days.txt"
    }
}
pub fn open(fs: &dyn Files, p: Place, today: Date) -> Res<List> {
    List::open(fs, p, today, false)
}
impl List {
    pub(crate) fn open(fs: &dyn Files, p: Place, today: Date, todo: bool) -> Res<Self> {
        recover(fs)?;
        let path = format!("{}/{}", p.root(), file(todo));
        match fs.read(&path, 65000) {
            Ok(v) => Self::read(String::from_utf8(v).map_err(|_| BAD)?, today, todo),
            Err(Error::Missing) => Self::read(String::new(), today, todo),
            Err(e) => Err(e),
        }
    }
    pub fn read(raw: String, today: Date, todo: bool) -> Res<Self> {
        if raw.len() > 65000 || raw.contains('\0') {
            return Err(BAD);
        }
        let mut this = Self { raw, rows: Vec::new(), todo, today };
        this.rows.try_reserve_exact(200).map_err(|_| Error::NoMemory)?;
        this.index();
        Ok(this)
    }
    fn index(&mut self) {
        self.rows.clear();
        let mut at = if self.raw.starts_with('\u{feff}') { 3 } else { 0 };
        for line in self.raw[at..].split_inclusive('\n') {
            if parse(line, self.todo, self.today).is_some() {
                self.rows.push(at..at + line.len());
                if self.rows.len() == 200 {
                    break;
                }
            }
            at += line.len()
        }
    }
    pub fn entries(&self) -> impl Iterator<Item = Item> + '_ {
        self.rows.iter().filter_map(|r| parse(&self.raw[r.clone()], self.todo, self.today))
    }
    pub fn text(&self) -> &str {
        &self.raw
    }
    pub fn save(&self, fs: &dyn Files) -> Res<()> {
        let mut tx = Tx::begin(fs)?;
        tx.write(file(self.todo), |s| s.put(self.raw.as_bytes()))?;
        tx.commit()
    }
    pub fn remove(&mut self, i: usize) -> Res<()> {
        let r = self.rows.get(i).ok_or(BAD)?.clone();
        self.raw.replace_range(r, "");
        self.index();
        Ok(())
    }
    /// None appends a new line.
    pub fn set(&mut self, i: Option<usize>, item: &Item) -> Res<()> {
        // a longer one that somebody has written elsewhere keeps its length
        let was = i.and_then(|i| self.rows.get(i)).map_or(0, |r| r.len());
        if item.text.len() > was.max(320) || item.text.trim().is_empty() || item.text.contains(['\r', '\n', '\0']) {
            return Err(BAD);
        }
        let mut line = String::new();
        let nl = if self.raw.contains("\r\n") { "\r\n" } else { "\n" };
        let range = if let Some(j) = i {
            self.rows.get(j).ok_or(BAD)?.clone()
        } else {
            if self.rows.len() == 200 {
                return Err(Error::Full);
            }
            if !self.raw.is_empty() && !self.raw.ends_with('\n') {
                line.push_str(nl)
            }
            self.raw.len()..self.raw.len()
        };
        if self.todo {
            line.push_str(if item.done { "[x] " } else { "[ ] " })
        }
        if let Some(d) = item.date {
            if !valid(d) {
                return Err(BAD);
            }
            if !item.yearly || self.todo {
                line.push_str(&format!("{:04}-", d.year))
            }
            line.push_str(&format!("{:02}-{:02} ", d.month, d.day))
        } else if !self.todo {
            return Err(BAD);
        }
        line.push_str(item.text.trim());
        line.push_str(nl);
        if self.raw.len() - range.len() + line.len() > 65000 {
            return Err(Error::TooBig);
        }
        self.raw.try_reserve(line.len()).map_err(|_| Error::NoMemory)?;
        self.raw.replace_range(range, &line);
        self.index();
        Ok(())
    }
}
