// SPDX-License-Identifier: GPL-3.0-only
//! Text under a hand: up to 64 KB, with a cursor, marking, undoing to the very beginning, and lines or squares to lay it out in.
//!
//! Places are byte offsets that always lie between two letters. Letters can be measured only while drawing, so the text is laid
//! out by `fit`, called first of all in `bottom` or `top`; ways that depend on the layout (a line up, the place under the pen)
//! are remembered until then. Only the lines near a change are laid out again.
use alloc::{borrow::Cow, boxed::Box, collections::VecDeque, string::String, vec::Vec};
use core::ops::Range;
use ft_draw::{Font, Type};
use ft_text::{fold::is_mark, turn, wrap, Composer};

/// How the text is laid out
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layout {
    /// In lines of this width, in points
    Lines(Font, i32),
    /// One letter in each square, so many side by side; two figures share one, and a closing mark goes into the last one
    Squares(u16),
}
/// A way of the cursor
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Left,
    Right,
    Up,
    Down,
    /// Beginning and end of the line
    Home,
    End,
    /// Beginning and end of the text
    First,
    Last,
}
/// Something that has to wait for the layout
#[derive(Clone, Copy, Debug)]
enum Wish {
    Go(Way),
    /// Row, and how far from its beginning in points (or squares times 256)
    To(usize, f32),
}
/// One change: at this place, what went and what came
#[derive(Clone, Debug, PartialEq)]
struct Change {
    at: usize,
    old: Box<str>,
    new: Box<str>,
}
impl Change {
    fn size(&self) -> usize {
        self.old.len() + self.new.len() + 48
    }
}
/// Bytes that changes may take before the oldest ones become one
const MEMORY: usize = 64 << 10;
/// The largest text
pub const LIMIT: usize = 64 << 10;
/// Boxes to tick at the beginning of a line, as the DSi edition writes them
const OPEN: &str = "[ ] ";
const DONE: &str = "[x] ";
/// Points that a box takes in the line, whatever its letters would need
pub const BOX: i32 = 16;

pub struct Editor {
    text: String,
    at: usize,
    mark: Option<usize>,
    limit: usize,
    changes: u32,
    /// Letters of the syllable that is being made lie between this and the cursor.
    open: usize,
    composer: Composer,
    /// Before the last stroke: where, what stood there, how it was made, how many bytes stand there now
    stroke: Option<(usize, String, Composer, usize)>,

    layout: Option<Layout>,
    /// Where each row begins. There is always one.
    rows: Vec<u32>,
    /// What has changed since the rows were made: the first byte, the end now, how much longer the text is
    stale: Option<(usize, usize, isize)>,
    wishes: Vec<(Wish, bool)>,
    /// How far right the cursor wants to be while it goes up and down
    aim: Option<f32>,
    /// A line without any letters begins on the right as well: for languages that are read from there
    pub right: bool,

    done: VecDeque<Change>,
    undone: Vec<Change>,
    size: usize,
    /// The text of the beginning, and whether changes that led away from it are gone
    first: Box<str>,
    gone: bool,
    /// The next change does not belong to the one before.
    apart: bool,
}
impl Editor {
    /// `limit`: bytes, at most 64 KB
    pub fn new(limit: usize) -> Editor {
        Editor {
            text: String::new(),
            at: 0,
            mark: None,
            limit: limit.min(LIMIT),
            changes: 0,
            open: 0,
            composer: Composer::new(),
            stroke: None,
            layout: None,
            rows: alloc::vec![0],
            stale: None,
            wishes: Vec::new(),
            aim: None,
            right: false,
            done: VecDeque::new(),
            undone: Vec::new(),
            size: 0,
            first: Box::default(),
            gone: false,
            apart: true,
        }
    }
    /// Takes over a text; the cursor stands behind it. This is the beginning for `undo`. Line ends become `\n`; what is longer
    /// than the limit is cut.
    pub fn set(&mut self, text: &str) {
        let mut own = String::with_capacity(text.len().min(self.limit) + 64);
        for c in text.chars().filter(|c| *c != '\r' && *c != '\0') {
            if own.len() + c.len_utf8() > self.limit {
                break;
            }
            own.push(c);
        }
        let changes = self.changes.wrapping_add(1);
        let new = Editor { right: self.right, ..Editor::new(self.limit) };
        *self = Editor { at: own.len(), first: own.as_str().into(), text: own, changes, ..new };
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn at(&self) -> usize {
        self.at
    }
    /// Counts up with every change of the text: for `Keeper::touched`
    pub fn changes(&self) -> u32 {
        self.changes
    }
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
    pub fn marked(&self) -> Option<Range<usize>> {
        self.mark.filter(|&m| m != self.at).map(|m| m.min(self.at)..m.max(self.at))
    }
    /// The syllable that is being made, for the line under it
    pub fn open(&self) -> Option<Range<usize>> {
        (self.composer.open() && self.open < self.at).then_some(self.open..self.at)
    }

    // Changing

    /// The one way in which the text changes. `keep`: the letter that is being made stays open.
    fn change(&mut self, r: Range<usize>, new: &str, keep: bool) -> bool {
        if self.text.len() - r.len() + new.len() > self.limit {
            return false;
        }
        if self.text[r.clone()] == *new {
            // the same letters again: nothing to undo, but nothing is marked any more
            (self.at, self.mark, self.aim) = (r.start + new.len(), None, None);
            if !keep {
                self.close();
            }
            return true;
        }
        let old: Box<str> = self.text[r.clone()].into();
        self.note(Change { at: r.start, old, new: new.into() }, keep);
        self.undone.clear();
        self.splice(r, new);
        if !keep {
            self.close();
        }
        true
    }
    fn splice(&mut self, r: Range<usize>, new: &str) {
        let more = new.len() as isize - r.len() as isize;
        let (lo, hi, all) = self.stale.unwrap_or((r.start, r.end, 0));
        self.stale = Some((lo.min(r.start), hi.max(r.end).saturating_add_signed(more), all + more));
        self.text.replace_range(r.clone(), new);
        (self.at, self.mark, self.aim) = (r.start + new.len(), None, None);
        self.changes = self.changes.wrapping_add(1);
    }
    /// Remembers a change, as part of the one before while a word is typed or taken back
    fn note(&mut self, c: Change, keep: bool) {
        let blank = |s: &str| s.chars().next_back().is_none_or(char::is_whitespace);
        if let Some(last) = self.done.back_mut().filter(|_| !self.apart) {
            let end = last.at + last.new.len();
            if c.at >= last.at && c.at + c.old.len() == end {
                // typing goes on; after a blank a new word begins
                let word = !blank(&last.new) || c.new.chars().all(char::is_whitespace);
                let made = keep && !c.old.is_empty();
                if made || word && c.old.is_empty() && last.new.len() < 200 {
                    let mut new = String::from(&last.new[..c.at - last.at]);
                    new.push_str(&c.new);
                    self.size -= last.size();
                    last.new = new.into();
                    self.size += last.size();
                    if last.new == last.old {
                        self.size -= last.size();
                        self.done.pop_back();
                        self.apart = true;
                    }
                    return;
                }
            } else if c.new.is_empty() && last.new.is_empty() && c.at + c.old.len() == last.at && last.old.len() < 200 {
                // so does taking back
                let mut old = String::from(&*c.old);
                old.push_str(&last.old);
                self.size -= last.size();
                (last.at, last.old) = (c.at, old.into());
                self.size += last.size();
                return;
            }
        }
        self.apart = false;
        self.size += c.size();
        self.done.push_back(c);
        while self.size > MEMORY {
            let Some(c) = self.done.pop_front() else { break };
            self.size -= c.size();
            self.gone = true;
        }
    }
    /// Ends the syllable that is being made. What comes next is another thing to undo.
    fn close(&mut self) {
        self.composer.end();
        self.stroke = None;
        self.open = self.at;
    }
    /// What comes next is another thing to undo: call it when the hand has rested for a second.
    pub fn rest(&mut self) {
        self.apart = true;
    }
    pub fn can_undo(&self) -> bool {
        self.gone || !self.done.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }
    /// Takes back the last word, or whatever was done at once. Reaches the beginning always: when a long afternoon does not fit
    /// into the memory, its earliest part goes in one step.
    pub fn undo(&mut self) -> bool {
        self.close();
        let c = match self.done.pop_back() {
            Some(c) => {
                self.size -= c.size();
                c
            }
            None if self.gone => {
                self.gone = false;
                between(&self.first, &self.text)
            }
            None => return false,
        };
        self.splice(c.at..c.at + c.new.len(), &c.old);
        self.close();
        self.undone.push(c);
        self.apart = true;
        true
    }
    pub fn redo(&mut self) -> bool {
        let Some(c) = self.undone.pop() else { return false };
        self.splice(c.at..c.at + c.old.len(), &c.new);
        self.close();
        self.apart = true;
        self.size += c.size();
        self.done.push_back(c);
        true
    }
    /// Letters of the keyboard: `ㄱ`, `ㅏ`, `a`, `7`. Korean ones join. False when the paper is full.
    pub fn key(&mut self, letters: &str) -> bool {
        self.typed(|composer, s| letters.chars().for_each(|c| composer.key(s, c)))
    }
    /// Other letters instead of those of the last `key`: for keys that turn one letter into another (`ㄱ` `ㅋ` `ㄲ`). Nothing in
    /// between may have moved the cursor; otherwise this is `key`.
    pub fn key_again(&mut self, letters: &str) -> bool {
        let Some((at, old, composer, long)) =
            self.stroke.take().filter(|s| s.0 + s.3 == self.at && self.wishes.is_empty())
        else {
            return self.key(letters);
        };
        let before = (self.composer.clone(), self.open);
        self.composer = composer.clone();
        let mut s = old.clone();
        letters.chars().for_each(|c| self.composer.key(&mut s, c));
        if !self.change(at..at + long, &s, true) {
            (self.composer, self.open) = before;
            return false;
        }
        self.stroke = Some((at, old, composer, s.len()));
        self.opens(&s);
        true
    }
    fn opens(&mut self, typed: &str) {
        let last = typed.chars().next_back().filter(|_| self.composer.open()).map_or(0, char::len_utf8);
        self.open = self.at - last;
    }
    fn typed(&mut self, f: impl FnOnce(&mut Composer, &mut String)) -> bool {
        self.settle();
        let had = self.marked();
        let r = match &had {
            Some(r) => {
                self.composer.end();
                self.apart = true;
                r.clone()
            }
            None => self.open.min(self.at)..self.at,
        };
        let mut s = if had.is_some() { String::new() } else { String::from(&self.text[r.clone()]) };
        let (before, old) = (self.composer.clone(), s.clone());
        f(&mut self.composer, &mut s);
        if !self.change(r.clone(), &s, true) {
            self.composer = before;
            return false;
        }
        self.stroke = Some((r.start, old, before, s.len()));
        self.opens(&s);
        true
    }
    /// Puts something in at the cursor, in place of what is marked. False when there is no room for all of it.
    pub fn insert(&mut self, s: &str) -> bool {
        self.settle();
        let r = self.marked().unwrap_or(self.at..self.at);
        self.composer.end();
        let whole = s.chars().nth(1).is_some() || !r.is_empty();
        self.apart |= whole;
        let ok = self.change(r, s, false);
        self.apart |= whole;
        ok
    }
    /// A new line. After a line with a box comes another box; an empty box goes away instead.
    pub fn enter(&mut self) -> bool {
        self.settle();
        let line = self.line();
        match self.text[line.clone()].len() {
            4 if tick(&self.text[line.clone()]).is_some() => self.change(line, "", false),
            _ if self.at >= line.start + 4 && tick(&self.text[line]).is_some() => self.insert("\n[ ] "),
            _ => self.insert("\n"),
        }
    }
    /// Takes back one stroke of the syllable that is being made, otherwise what is marked or the letter before the cursor.
    /// False when there is nothing.
    pub fn back(&mut self) -> bool {
        self.settle();
        if let Some(r) = self.marked() {
            self.composer.end();
            self.apart = true;
            return self.change(r, "", false);
        }
        if self.open().is_some() {
            return self.typed(|composer, s| _ = composer.back(s));
        }
        let from = match self.text[..self.at].strip_suffix(OPEN).or_else(|| self.text[..self.at].strip_suffix(DONE)) {
            // a box goes at once
            Some(rest) if rest.is_empty() || rest.ends_with('\n') => rest.len(),
            _ => before(&self.text, self.at),
        };
        from < self.at && self.change(from..self.at, "", false)
    }

    // Boxes

    /// The line of the text (not the row) in which the cursor stands, without its end
    fn line(&self) -> Range<usize> {
        line_at(&self.text, self.at)
    }
    /// Puts a box before this line, or takes it away.
    pub fn give_box(&mut self) -> bool {
        self.settle();
        let (at, line) = (self.at, self.line());
        self.apart = true;
        let has = tick(&self.text[line.clone()]).is_some();
        let ok = if has {
            self.change(line.start..line.start + 4, "", false)
        } else {
            self.change(line.start..line.start, OPEN, false)
        };
        if ok {
            self.at = if has { at.saturating_sub(4).max(line.start) } else { at + 4 };
            self.close();
        }
        self.apart = true;
        ok
    }
    /// Ticks the box of the line that begins in this row, or takes the tick away. False if there is none.
    pub fn tick(&mut self, row: usize) -> bool {
        self.settle();
        let start = self.row(row).start;
        let Some(done) = self.ticked(row) else { return false };
        let at = self.at;
        self.apart = true;
        self.change(start..start + 4, if done { OPEN } else { DONE }, false);
        (self.at, self.apart) = (at, true);
        self.close();
        true
    }
    /// The row begins with a box: whether it is ticked
    pub fn ticked(&self, row: usize) -> Option<bool> {
        let start = self.row(row).start;
        (start == 0 || self.text.as_bytes().get(start - 1) == Some(&b'\n')).then(|| tick(&self.text[start..]))?
    }

    /// The line of the text that a row is a part of: where it begins, and whether it is ticked
    pub fn head(&self, row: usize) -> (usize, bool) {
        let start = self.text[..self.row(row).start].rfind('\n').map_or(0, |i| i + 1);
        (start, tick(&self.text[start..]) == Some(true))
    }

    // Where the cursor goes

    /// Moves the cursor; `mark`: what it passes is marked.
    pub fn go(&mut self, way: Way, mark: bool) {
        self.wish(Wish::Go(way), mark);
    }
    /// The pen points at a row, so many points from its beginning (`Squares`: squares). Beyond the last row is the end.
    pub fn point(&mut self, row: usize, x: f32, mark: bool) {
        self.wish(Wish::To(row, x), mark);
    }
    fn wish(&mut self, w: Wish, mark: bool) {
        // one pen, one place
        if let (Some((Wish::To(..), m)), Wish::To(..)) = (self.wishes.last_mut(), w) {
            if *m == mark {
                self.wishes.pop();
            }
        }
        self.wishes.push((w, mark));
        self.close();
        self.apart = true;
        // left and right need no layout
        if self.wishes.iter().all(|w| matches!(w.0, Wish::Go(Way::Left | Way::Right | Way::First | Way::Last))) {
            self.settle();
        }
    }
    /// Places the cursor. The next letter goes there.
    pub fn go_to(&mut self, at: usize, mark: bool) {
        self.wishes.clear();
        self.close();
        self.apart = true;
        self.stand(at, mark);
        self.aim = None;
    }
    pub fn mark_all(&mut self) {
        self.go_to(0, false);
        self.go_to(self.text.len(), true);
    }
    /// The word at the cursor, or the blanks between two
    pub fn mark_word(&mut self) {
        self.settle();
        let kind = |c: char| (c == '\n') as u8 * 2 + c.is_whitespace() as u8;
        let Some(here) = self.text[self.at..].chars().next().or(self.text[..self.at].chars().next_back()).map(kind)
        else {
            return;
        };
        let left = self.text[..self.at].trim_end_matches(|c| kind(c) == here).len();
        let rest = &self.text[self.at..];
        let right = self.at + rest.len() - rest.trim_start_matches(|c| kind(c) == here).len();
        self.go_to(left, false);
        self.go_to(right, true);
    }
    pub fn unmark(&mut self) {
        self.mark = None;
    }
    /// What is marked, for keeping
    pub fn copy(&self) -> Option<&str> {
        Some(&self.text[self.marked()?])
    }
    pub fn cut(&mut self) -> Option<String> {
        self.settle();
        let s = String::from(self.copy()?);
        self.back();
        Some(s)
    }
    /// The next place of a word after the cursor, from the beginning again when there is none, small and capital letters alike.
    /// It is marked.
    pub fn find(&mut self, what: &str) -> bool {
        self.seek(what, false)
    }
    /// The one before it, from the end again when there is none
    pub fn find_back(&mut self, what: &str) -> bool {
        self.seek(what, true)
    }
    fn seek(&mut self, what: &str, back: bool) -> bool {
        self.settle();
        let n = what.chars().count();
        if n == 0 {
            return false;
        }
        // Korean has no capital letters, and most of a text is Korean
        let low = |c: char| {
            if c.is_ascii() {
                c.to_ascii_lowercase()
            } else if c >= '\u{1100}' {
                c
            } else {
                c.to_lowercase().next().unwrap_or(c)
            }
        };
        let same = |at: usize| {
            let mut a = self.text[at..].chars();
            what.chars().all(|w| a.next().is_some_and(|c| c == w || low(c) == low(w)))
        };
        let from = self.marked().map_or(self.at, |r| if back { r.start } else { r.end });
        let here = |i: &usize| self.text.is_char_boundary(*i) && same(*i);
        let (before, after) = (0..from, from..self.text.len());
        let at = if back { before.rev().chain(after.rev()).find(here) } else { after.chain(before).find(here) };
        let Some(at) = at else { return false };
        let end = at + self.text[at..].chars().take(n).map(char::len_utf8).sum::<usize>();
        self.go_to(at, false);
        self.go_to(end, true);
        true
    }
    fn stand(&mut self, at: usize, mark: bool) {
        let old = self.at;
        self.at = floor(&self.text, at);
        // nobody stands inside a box: from the right the way goes on over it
        let line = line_at(&self.text, self.at).start;
        if self.at < line + 4 && tick(&self.text[line..]).is_some() {
            self.at = if old == line + 4 && at < old && line > 0 { line - 1 } else { line + 4 };
        }
        self.mark = if mark { self.mark.or(Some(old)) } else { None };
    }
    /// Fulfils wishes that still wait, with the layout as it was last: somebody types before the picture is made.
    fn settle(&mut self) {
        let wishes = core::mem::take(&mut self.wishes);
        for (w, mark) in wishes {
            // where it is written from the right, the next letter is the one on the left
            let turned = matches!(w, Wish::Go(Way::Left | Way::Right)) && {
                let line = &self.text[line_at(&self.text, self.at)];
                turn::needed(line) && turn::from_right(&line[if tick(line).is_some() { 4 } else { 0 }..])
            };
            let at = match w {
                Wish::Go(way @ (Way::Left | Way::Right)) if (way == Way::Left) != turned => {
                    self.marked().filter(|_| !mark).map_or_else(|| before(&self.text, self.at), |r| r.start)
                }
                Wish::Go(Way::Left | Way::Right) => {
                    self.marked().filter(|_| !mark).map_or_else(|| after(&self.text, self.at), |r| r.end)
                }
                Wish::Go(Way::First) => 0,
                Wish::Go(Way::Last) => self.text.len(),
                Wish::Go(Way::Home) => self.row(self.row_of(self.at)).start,
                Wish::Go(Way::End) => self.end_of(self.row_of(self.at)),
                Wish::Go(Way::Up | Way::Down) | Wish::To(..) => continue,
            };
            self.stand(at, mark);
            self.aim = None;
        }
    }

    // Laying out

    /// Lays the text out and moves the cursor to where it was sent. Call it first of all while drawing; without a change it
    /// costs nothing.
    pub fn fit(&mut self, t: &Type, layout: Layout) {
        self.fit_with(&|f, c| t.letter(f, c), layout)
    }
    fn fit_with(&mut self, letter: &dyn Fn(Font, char) -> i32, layout: Layout) {
        if self.layout != Some(layout) {
            (self.layout, self.stale) = (Some(layout), Some((0, self.text.len(), 0)));
            self.rows.clear();
            self.rows.push(0);
        }
        if let Some(stale) = self.stale.take() {
            self.wrap(letter, layout, stale);
        }
        for (w, mark) in core::mem::take(&mut self.wishes) {
            let here = self.row_of(self.at);
            let last = self.rows.len() - 1;
            let at = match w {
                Wish::Go(way @ (Way::Up | Way::Down)) => {
                    let x = self.aim.unwrap_or_else(|| self.x_with(letter, here, self.at));
                    let to = if way == Way::Up { here.checked_sub(1) } else { Some(here + 1).filter(|&r| r <= last) };
                    let at = match to {
                        Some(r) => self.place_with(letter, r, x),
                        None if way == Way::Up => self.row(here).start,
                        None => self.row(here).end,
                    };
                    self.stand(at, mark);
                    self.aim = Some(x);
                    continue;
                }
                Wish::To(row, _) if row > last => self.text.len(),
                Wish::To(row, x) => self.place_with(letter, row, x),
                w => {
                    self.wishes.push((w, mark));
                    self.settle();
                    continue;
                }
            };
            self.stand(at, mark);
            self.aim = None;
        }
    }
    /// The rows from the change on, until one begins where one did before
    fn wrap(&mut self, letter: &dyn Fn(Font, char) -> i32, layout: Layout, (lo, hi, more): (usize, usize, isize)) {
        // a row looks a little further than its end before it decides where that is: back to the first one that has seen this place
        let seen = |from: usize| {
            let part = self.text[from..lo].trim_end();
            match layout {
                // the letters of a box may be wider than the box
                Layout::Lines(f, width) => part.chars().map(|c| letter(f, c)).sum::<i32>() <= width + 4 * BOX,
                Layout::Squares(n) => part.chars().count() <= n as usize * 2 + 6,
            }
        };
        let goes_on = |i: usize| self.text.as_bytes().get((self.rows[i] as usize).wrapping_sub(1)) != Some(&b'\n');
        let mut first = self.row_of(lo);
        while first > 0 && goes_on(first) && seen(self.rows[first - 1] as usize) {
            first -= 1;
        }
        let mut old = first + 1;
        let mut new = Vec::new();
        let mut at = self.rows[first] as usize;
        let same = loop {
            let next = row_end(&self.text, at, letter, layout);
            let Some(next) = next else { break self.rows.len() };
            new.push(next as u32);
            at = next;
            // the letter before counts as well: a line end makes a box out of `[ ] `
            if next > hi {
                let was = next.saturating_add_signed(-more);
                while self.rows.get(old).is_some_and(|&r| (r as usize) < was) {
                    old += 1;
                }
                if self.rows.get(old).is_some_and(|&r| r as usize == was) {
                    break old + 1;
                }
            }
        };
        self.rows[same..].iter_mut().for_each(|r| *r = (*r as usize).saturating_add_signed(more) as u32);
        self.rows.splice(first + 1..same, new);
    }
    pub fn rows(&self) -> usize {
        self.rows.len()
    }
    /// The part of the text in a row, without the line end. A row that does not exist is empty and lies at the end.
    pub fn row(&self, i: usize) -> Range<usize> {
        // between a change and `fit` the rows are those of the old text
        let place = |i: usize| self.rows.get(i).map_or(self.text.len(), |&r| floor(&self.text, r as usize));
        let (start, next) = (place(i), place(i + 1));
        start..next - (next > start && self.text.as_bytes()[next - 1] == b'\n') as usize
    }
    /// The row in which a place lies
    pub fn row_of(&self, at: usize) -> usize {
        self.rows.partition_point(|&r| r as usize <= at).saturating_sub(1)
    }
    /// This row belongs to a line that begins on the right of the paper.
    pub fn from_right(&self, row: usize) -> bool {
        self.runs_left(&self.row(row))
    }
    fn runs_left(&self, r: &Range<usize>) -> bool {
        let line = line_at(&self.text, r.start);
        let line = &self.text[line.start + self.box_at(line.start)..line.end];
        turn::from_right(line) || self.right && !line.chars().any(char::is_alphabetic)
    }
    /// How far from the left edge of the paper the letters of a row begin that stands on the right. Its box has the right end.
    pub fn indent(&self, t: &Type, row: usize) -> f32 {
        let r = self.row(row);
        self.indent_with(&|f, c| t.letter(f, c), &r) + if self.box_at(r.start) > 0 { BOX as f32 } else { 0.0 }
    }
    /// The same from where a box on the left would stand
    fn indent_with(&self, letter: &dyn Fn(Font, char) -> i32, r: &Range<usize>) -> f32 {
        let Some(Layout::Lines(f, wide)) = self.layout else { return 0.0 };
        let boxed = if self.box_at(r.start) > 0 { 2 * BOX } else { 0 };
        (wide - boxed - turn::seen(&self.printed(r)).chars().map(|c| letter(f, c)).sum::<i32>()) as f32
    }
    /// This place in a row, as `point` counts, is on its box.
    pub fn on_box(&self, row: usize, x: f32) -> bool {
        let side = match self.layout {
            Some(Layout::Squares(n)) => (1.0, n as f32),
            Some(Layout::Lines(_, wide)) => (BOX as f32, wide as f32),
            None => return false,
        };
        self.ticked(row).is_some() && if self.from_right(row) { x > side.1 - side.0 } else { x < side.0 }
    }
    /// How far a place is from the left edge of the paper, in points (`Squares`: squares)
    pub fn x(&self, t: &Type, at: usize) -> f32 {
        self.x_in(t, self.row_of(at), at)
    }
    /// The same in a certain row: the end of a row that goes on is the beginning of the next one as well.
    pub fn x_in(&self, t: &Type, row: usize, at: usize) -> f32 {
        self.x_with(&|f, c| t.letter(f, c), row, at)
    }
    fn x_with(&self, letter: &dyn Fn(Font, char) -> i32, row: usize, at: usize) -> f32 {
        let (r, x) = (self.row(row), self.x_from_left(letter, row, at));
        match self.layout {
            _ if !self.runs_left(&r) => x,
            Some(Layout::Squares(n)) => n as f32 - x,
            _ => x + self.indent_with(letter, &r),
        }
    }
    /// The same if every row began at the left edge
    fn x_from_left(&self, letter: &dyn Fn(Font, char) -> i32, row: usize, at: usize) -> f32 {
        let r = self.row(row);
        let end = floor(&self.text, at.min(r.end)).max(r.start);
        match self.layout {
            Some(Layout::Squares(n)) => {
                // before the square that holds the letter behind this place; two figures in one: between them
                let mut x = 0.0;
                for (c, i) in Cells::new(&self.text[r.clone()], n, self.box_at(r.start) > 0) {
                    let (from, to) = (r.start + c.start, r.start + c.end);
                    if end <= from {
                        return i as f32;
                    }
                    x = if end < to { i as f32 + 0.5 } else { i as f32 + 1.0 };
                    if end < to {
                        break;
                    }
                }
                x
            }
            _ if self.turned(&r).is_some() => self.turned_x(letter, &r, end).0,
            _ => self.steps(letter, r).take_while(|s| s.0 < end).last().map_or(0.0, |s| s.1),
        }
    }
    /// What stands in a row behind its box, if its letters do not stand one behind the other: Hebrew, Arabic, India
    fn turned(&self, r: &Range<usize>) -> Option<Cow<'_, str>> {
        let s = self.printed(r);
        (turn::needed(&s) && !matches!(self.layout, Some(Layout::Squares(_)))).then_some(s)
    }
    /// A row behind its box as it goes to be drawn. The rows of one line run all the same way: a sign in front says so where a
    /// row begins with letters of the other.
    pub fn printed(&self, r: &Range<usize>) -> Cow<'_, str> {
        let s = &self.text[r.start + self.box_at(r.start)..r.end];
        let line = if turn::needed(s) { line_at(&self.text, r.start) } else { r.clone() };
        if line.start == r.start {
            return s.into();
        }
        let line = &self.text[line.start + self.box_at(line.start)..line.end];
        match (turn::from_right(line), turn::from_right(s)) {
            (true, false) => ["\u{200F}", s].concat().into(),
            (false, true) => ["\u{200E}", s].concat().into(),
            _ => s.into(),
        }
    }
    /// How far a place in such a row is from its left end, and whether the next letter goes to the left of it
    fn turned_x(&self, letter: &dyn Fn(Font, char) -> i32, r: &Range<usize>, at: usize) -> (f32, bool) {
        let font = if let Some(Layout::Lines(f, _)) = self.layout { f } else { Font::Body };
        let boxed = self.box_at(r.start);
        let Some(at) = at.checked_sub(r.start + boxed) else {
            return ((at - r.start) as f32 * BOX as f32 / 4.0, false);
        };
        let s = self.turned(r).unwrap_or_default();
        // the sign in front counts as well
        let sign = s.len() - (r.end - r.start - boxed);
        let (x, left) = turn::place(&s, sign + at, &|c| letter(font, c));
        (x as f32 + if boxed > 0 { BOX as f32 } else { 0.0 }, left)
    }
    /// The letters to the left of a place: they are the next ones, not the ones before
    pub fn leftward(&self, t: &Type, at: usize) -> bool {
        let r = self.row(self.row_of(at));
        if let Some(Layout::Squares(_)) = self.layout {
            return self.runs_left(&r);
        }
        self.turned(&r).is_some() && self.turned_x(&|f, c| t.letter(f, c), &r, at.clamp(r.start, r.end)).1
    }
    /// From where to where a part of the text goes in a row: more than one place where Latin and Arabic letters stand together
    pub fn spans(&self, t: &Type, row: usize, part: Range<usize>) -> Vec<(f32, f32)> {
        let r = self.row(row);
        let (Some(s), Some(Layout::Lines(f, _))) = (self.turned(&r), self.layout) else {
            let (a, b) = (self.x_in(t, row, part.start), self.x_in(t, row, part.end));
            return [if b < a { (b, a) } else { (a, b) }].into();
        };
        let boxed = self.box_at(r.start);
        let from = r.start + boxed;
        let place = |at: usize| s.len() + at.clamp(from, r.end) - r.end;
        let mut x = if boxed > 0 { BOX as f32 } else { 0.0 };
        if self.runs_left(&r) {
            x += self.indent_with(&|f, c| t.letter(f, c), &r);
        }
        let mut all: Vec<(f32, f32)> = Vec::new();
        for (c, inside) in turn::marked(&s, place(part.start)..place(part.end)) {
            let next = x + t.letter(f, c) as f32;
            match all.last_mut().filter(|l| l.1 == x) {
                _ if !inside => {}
                Some(l) => l.1 = next,
                None => all.push((x, next)),
            }
            x = next;
        }
        all
    }
    /// The letters of a row: where each begins, and how far its end is from the beginning of the row
    fn steps<'a>(
        &'a self,
        letter: &'a dyn Fn(Font, char) -> i32,
        r: Range<usize>,
    ) -> impl Iterator<Item = (usize, f32)> + 'a {
        let font = if let Some(Layout::Lines(f, _)) = self.layout { f } else { Font::Body };
        let boxed = self.box_at(r.start);
        let mut x = 0;
        self.text[r.clone()].char_indices().map(move |(i, c)| {
            x += if i < boxed { BOX / 4 } else { letter(font, c) };
            (r.start + i, x as f32)
        })
    }
    /// 4 when a line with a box begins here
    fn box_at(&self, start: usize) -> usize {
        let begins = start == 0 || self.text.as_bytes().get(start - 1) == Some(&b'\n');
        if begins && tick(&self.text[start..]).is_some() {
            4
        } else {
            0
        }
    }
    /// The last place in a row. The end of a row that goes on is the beginning of the next one, so it lies one letter before.
    fn end_of(&self, row: usize) -> usize {
        let r = self.row(row);
        if self.rows.get(row + 1) == Some(&(r.end as u32)) && !r.is_empty() {
            before(&self.text, r.end)
        } else {
            r.end
        }
    }
    /// The place in a row nearest to `x`
    fn place_with(&self, letter: &dyn Fn(Font, char) -> i32, row: usize, x: f32) -> usize {
        let r = self.row(row);
        let x = match self.layout {
            _ if !self.runs_left(&r) => x,
            Some(Layout::Squares(n)) => n as f32 - x,
            _ => x - self.indent_with(letter, &r),
        };
        let boxed = r.start + self.box_at(r.start);
        // in a row from the right its beginning is not on the left
        let begin = if self.turned(&r).is_some() { f32::MAX } else { x.abs() };
        let (mut best, mut far) = (r.start, begin);
        let mut try_ = |at: usize, px: f32| {
            let d = (px - x).abs();
            if d < far {
                (best, far) = (at, d);
            }
        };
        if let Some(Layout::Squares(n)) = self.layout {
            for c in Cells::new(&self.text[r.clone()], n, boxed > r.start) {
                try_(r.start + c.0.start, c.1 as f32);
                try_(r.start + c.0.end, c.1 as f32 + 1.0);
            }
        } else if self.turned(&r).is_some() {
            for (i, c) in self.text[boxed..r.end].char_indices() {
                let next = boxed + i + c.len_utf8();
                if !self.text[next..].starts_with(is_mark) {
                    try_(next, self.turned_x(letter, &r, next).0);
                }
            }
            try_(boxed, self.turned_x(letter, &r, boxed).0);
        } else {
            for (i, end) in self.steps(letter, r.clone()) {
                let next = i + self.text[i..].chars().next().map_or(0, char::len_utf8);
                if !self.text[next..].starts_with(is_mark) {
                    try_(next, end);
                }
            }
        }
        best.min(self.end_of(row)).max(boxed.min(r.end))
    }
}
/// `[ ] ` or `[x] ` at the beginning: whether it is ticked
fn tick(line: &str) -> Option<bool> {
    if line.starts_with(OPEN) {
        Some(false)
    } else if line.starts_with(DONE) {
        Some(true)
    } else {
        None
    }
}
fn line_at(text: &str, at: usize) -> Range<usize> {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    start..text[at..].find('\n').map_or(text.len(), |i| at + i)
}
fn floor(text: &str, at: usize) -> usize {
    (0..=at.min(text.len())).rev().find(|&i| text.is_char_boundary(i)).unwrap_or(0)
}
/// The place one letter with its marks before
fn before(text: &str, at: usize) -> usize {
    let mut it = text[..at].char_indices().rev();
    it.find(|(_, c)| !is_mark(*c)).map_or(0, |(i, _)| i)
}
fn after(text: &str, at: usize) -> usize {
    let mut it = text[at..].char_indices().skip(1);
    it.find(|(_, c)| !is_mark(*c)).map_or(text.len(), |(i, _)| at + i)
}
/// The change that makes `new` out of `old`
fn between(old: &str, new: &str) -> Change {
    let start = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
    let start = floor(old, start);
    let same = old[start..].bytes().rev().zip(new[start..].bytes().rev()).take_while(|(a, b)| a == b).count();
    let end = (0..=same).rev().find(|n| old.is_char_boundary(old.len() - n)).unwrap_or(0);
    Change { at: start, old: old[start..old.len() - end].into(), new: new[start..new.len() - end].into() }
}
/// Where the row that begins at `at` ends and the next one begins. `None`: it is the last one.
fn row_end(text: &str, at: usize, letter: &dyn Fn(Font, char) -> i32, layout: Layout) -> Option<usize> {
    let rest = &text[at..];
    let first = at == 0 || text.as_bytes()[at - 1] == b'\n';
    let boxed = if first && tick(rest).is_some() { 4 } else { 0 };
    let next = at
        + match layout {
            Layout::Lines(f, width) => {
                boxed + wrap::row(&rest[boxed..], &|c| letter(f, c), (width - boxed as i32 * BOX / 4).max(8))
            }
            Layout::Squares(n) => squares(rest, n.max(2), boxed > 0),
        };
    // after the last line end comes one more row, an empty one
    (next < text.len() || next > at && text[..next].ends_with('\n')).then_some(next)
}
/// How much of a text goes into one row of squares
fn squares(text: &str, wide: u16, boxed: bool) -> usize {
    let mut cells = Cells::new(text, u16::MAX, boxed);
    for (r, i) in cells.by_ref() {
        if i >= wide {
            let c = text[r.clone()].chars().next().unwrap_or(' ');
            // a closing mark goes into the last square with the letter there, a blank stays on the margin
            if i != wide || !(c == ' ' || is_closing(c)) {
                return r.start;
            }
            // and the line that ends there ends with it, without an empty row
            return r.end + text[r.end..].starts_with('\n') as usize;
        }
    }
    cells.at + text[cells.at..].starts_with('\n') as usize
}
fn is_closing(c: char) -> bool {
    ".,!?:;)]}’”》」…。、』！？）".contains(c)
}

/// The squares of a row that is `wide` squares long: what is in each, and its number. A letter has one, two figures or two small
/// letters share one, and what stands behind a full row is in the last square as well. `boxed`: the row begins with the box of a
/// list, which has the first square.
pub struct Cells<'a> {
    row: &'a str,
    wide: u16,
    boxed: bool,
    at: usize,
    n: u16,
}
impl<'a> Cells<'a> {
    pub fn new(row: &'a str, wide: u16, boxed: bool) -> Cells<'a> {
        Cells { row, wide, boxed, at: 0, n: 0 }
    }
}
impl Iterator for Cells<'_> {
    type Item = (Range<usize>, u16);
    fn next(&mut self) -> Option<Self::Item> {
        let start = self.at;
        let c = self.row[start..].chars().next().filter(|&c| c != '\n')?;
        let mut end = after(self.row, start);
        let pair = |c: char| c.is_ascii_digit() as u8 + c.is_ascii_lowercase() as u8 * 2;
        if let Some(d) = self.row[end..].chars().next().filter(|&d| pair(c) != 0 && pair(c) == pair(d)) {
            end += d.len_utf8();
        }
        if core::mem::take(&mut self.boxed) {
            end = OPEN.len();
        }
        self.at = end;
        self.n = self.n.saturating_add(1);
        Some((start..end, (self.n - 1).min(self.wide.max(1) - 1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::Rng;

    fn letter(_: Font, c: char) -> i32 {
        match c {
            _ if is_mark(c) => 0,
            '\u{1100}'.. => 11,
            _ => 6,
        }
    }
    const LINES: Layout = Layout::Lines(Font::Body, 120);
    impl Editor {
        fn lay(&mut self, l: Layout) {
            self.fit_with(&letter, l);
        }
        fn shown(&mut self, l: Layout) -> String {
            self.lay(l);
            (0..self.rows()).map(|i| &self.text[self.row(i)]).collect::<Vec<_>>().join("|")
        }
        fn type_(&mut self, s: &str) {
            for c in s.chars() {
                match c {
                    ' ' => _ = self.insert(" "),
                    '\n' => _ = self.enter(),
                    '<' => _ = self.back(),
                    c => _ = self.key(c.encode_utf8(&mut [0; 4])),
                }
            }
        }
    }
    fn text(s: &str) -> Editor {
        let mut e = Editor::new(LIMIT);
        e.set(s);
        e.lay(LINES);
        e
    }
    /// A line that fills its squares and has its full stop in the last one is over: no empty row follows.
    #[test]
    fn a_full_row_ends_its_line() {
        for stop in [".", "。", " "] {
            let mut e = text(&["가나다라", stop, "\n마"].concat());
            assert_eq!(e.shown(Layout::Squares(4)), ["가나다라", stop, "\n|마"].concat().replace("\n", ""), "{stop}");
        }
    }
    #[test]
    fn typing_in_the_middle() {
        let mut e = text("오늘 했다");
        e.go(Way::Left, false);
        e.go(Way::Left, false);
        assert_eq!(e.at(), "오늘 ".len());
        e.type_("ㅊㅓㅇㅅㅗ");
        assert_eq!((e.text(), e.open()), ("오늘 청소했다", Some(10..13)));
        e.type_("ㄹ");
        assert_eq!(e.text(), "오늘 청솔했다");
        // the last consonant moves over
        e.type_("ㅡ<<");
        assert_eq!(e.text(), "오늘 청소했다");
        e.type_("ㄱㄱ<");
        assert_eq!(e.text(), "오늘 청소ㄱ했다");
        e.go(Way::Last, false);
        assert_eq!(e.open(), None);
        e.type_("<<");
        assert_eq!(e.text(), "오늘 청소ㄱ");
    }
    #[test]
    fn letters_that_turn_into_others() {
        let mut e = text("");
        e.key("ㄱ");
        e.key_again("ㅋ");
        assert_eq!(e.text(), "ㅋ");
        e.key("ㅣ");
        e.key_again("·");
        e.key_again("ㅓ");
        assert_eq!(e.text(), "커");
        e.key("ㄷ");
        e.key_again("ㅌ");
        e.key_again("ㄸ");
        e.key_again("ㄷ");
        assert_eq!(e.text(), "컫");
        e.key("ㅣ");
        assert_eq!(e.text(), "커디");
        // the last consonant moves over and back
        e.key_again("ㅏ");
        assert_eq!(e.text(), "커다");
        e.go(Way::First, false);
        e.key_again("ㄴ");
        assert_eq!(e.text(), "ㄴ커다");
        while e.undo() {}
        assert_eq!(e.text(), "");
    }
    #[test]
    fn undoing_goes_word_by_word() {
        let mut e = text("시작");
        e.type_(" ㄱㅏㄴㅏ ㄷㅏㄹㅏ");
        assert_eq!(e.text(), "시작 가나 다라");
        assert!(e.undo());
        assert_eq!(e.text(), "시작 가나 ");
        e.undo();
        assert_eq!((e.text(), e.can_undo(), e.can_redo()), ("시작 ", true, true));
        e.redo();
        e.redo();
        assert_eq!((e.text(), e.can_redo()), ("시작 가나 다라", false));
        e.type_("<<<");
        assert_eq!(e.text(), "시작 가나");
        e.undo();
        assert_eq!(e.text(), "시작 가나 다라");
        // a new way ends the old one
        e.type_("!");
        assert!(!e.can_redo());
        while e.undo() {}
        assert_eq!(e.text(), "시작");
    }
    #[test]
    fn boxes() {
        let mut e = text("우유\n빵");
        e.give_box();
        assert_eq!((e.text(), e.at()), ("우유\n[ ] 빵", e.text().len()));
        e.lay(LINES);
        assert_eq!((e.ticked(0), e.ticked(1)), (None, Some(false)));
        assert!(e.tick(1) && !e.tick(0));
        assert_eq!((e.text(), e.at()), ("우유\n[x] 빵", e.text().len()));
        e.enter();
        assert_eq!(e.text(), "우유\n[x] 빵\n[ ] ");
        // an empty one goes with the same key
        e.enter();
        assert_eq!(e.text(), "우유\n[x] 빵\n");
        e.go_to("우유\n[x] ".len(), false);
        e.lay(LINES);
        assert_eq!(e.x_with(&letter, e.row_of(e.at()), e.at()), BOX as f32);
        e.go(Way::Left, false);
        assert_eq!(e.at(), "우유".len());
        e.go(Way::Right, false);
        assert_eq!(e.at(), "우유\n[x] ".len());
        e.back();
        assert_eq!(e.text(), "우유\n빵\n");
    }
    #[test]
    fn up_down_and_the_pen() {
        let mut e = text("첫 줄은 꽤 길어서 두 줄로 나뉜다\n짧다\nthe last line of this text");
        assert_eq!(e.shown(LINES), "첫 줄은 꽤 길어서 두 |줄로 나뉜다|짧다|the last line of |this text");
        e.go_to(0, false);
        (0..3).for_each(|_| e.go(Way::Right, false));
        e.go(Way::Down, false);
        e.lay(LINES);
        assert_eq!(e.row_of(e.at()), 1);
        e.go(Way::Down, false);
        e.go(Way::Down, false);
        e.lay(LINES);
        assert_eq!(&e.text()[e.at()..], "ast line of this text");
        // it remembers how far right it was
        e.go(Way::End, false);
        e.lay(LINES);
        assert_eq!(e.row_of(e.at()), 3);
        e.go(Way::Up, false);
        e.go(Way::Up, true);
        e.lay(LINES);
        assert_eq!(e.copy(), Some("\n짧다"), "{:?}", e.marked());
        e.point(1, 0.0, false);
        e.point(1, 500.0, true);
        e.lay(LINES);
        assert_eq!(e.copy(), Some("줄로 나뉜다"));
        e.point(99, 0.0, false);
        e.lay(LINES);
        assert_eq!(e.at(), e.text().len());
        e.mark_word();
        assert_eq!(e.copy(), Some("text"));
        assert!(e.find("LINE") && e.copy() == Some("line") && !e.find("없다"));
    }
    /// What is marked gives way to what is typed, also when that is the same letter.
    #[test]
    fn typing_over_what_is_marked() {
        for typed in ["ab", "xb"] {
            let mut e = text("a");
            e.mark_all();
            e.type_(typed);
            assert_eq!((e.text(), e.marked()), (typed, None));
        }
        let mut e = text("가 나");
        e.go_to("가".len(), false);
        e.go(Way::Right, true);
        e.type_("  ");
        assert_eq!(e.text(), "가  나");
    }
    #[test]
    fn squares_hold_letters() {
        let mut e = text("가나다라. 마바 2025년 abC\n끝");
        assert_eq!(e.shown(Layout::Squares(4)), "가나다라.| 마바 |2025년 |abC|끝");
        // a box has one square
        assert_eq!(text("[x] 가나다라").shown(Layout::Squares(4)), "[x] 가나다|라");
        let row = e.row(0);
        let cells: Vec<_> = Cells::new(&e.text()[row], 4, false).map(|c| c.1).collect();
        assert_eq!(cells, [0, 1, 2, 3, 3]);
        e.go_to("가나다라. 마바 20".len(), false);
        assert_eq!(e.x_with(&letter, e.row_of(e.at()), e.at()), 1.0);
        assert_eq!(e.x_with(&letter, e.row_of(e.at() - 1), e.at() - 1), 0.5);
        e.point(2, 2.1, false);
        e.lay(Layout::Squares(4));
        assert_eq!(&e.text()[e.at()..], "년 abC\n끝");
    }
    #[test]
    fn the_paper_is_full() {
        let mut e = Editor::new(20);
        e.set("0123456789\r\nabcdefghijkl");
        assert_eq!(e.text(), "0123456789\nabcdefghi");
        assert!(!e.key("a") && !e.insert("한") && !e.enter());
        assert_eq!(e.text().len(), 20);
        e.back();
        assert!(!e.key("ㄱ") && e.key("z"));
        e.undo();
        e.undo();
        assert_eq!(e.text(), "0123456789\nabcdefghi");
    }
    /// Whatever the hand does: the rows are those of a text that was laid out at once, and undoing leads to the beginning.
    #[test]
    fn any_hand_at_all() {
        let words = ["가", "나비가 날아간다 ", "word ", "\n", "[ ] ", "12", "é", "e\u{301}", ".", "ㅎ", " ", "日本 "];
        for seed in 0..30 {
            let mut r = Rng::new(seed);
            let start: String = (0..r.below(400)).map(|_| words[r.below(12) as usize]).collect();
            let mut e = text(&start);
            let l = if seed % 2 == 0 { LINES } else { Layout::Squares(7) };
            for i in 0..4000 {
                let mark = r.below(4) == 0;
                match r.below(24) {
                    0..=6 => _ = e.key(["ㄱ", "ㅏ", "ㄴ", "ㅣ", "ㅆ", "a", "7", "ㅞ"][r.below(8) as usize]),
                    7 => _ = e.key_again(["ㅋ", "ㅗ", "·", ""][r.below(4) as usize]),
                    8 => _ = e.insert(words[r.below(12) as usize]),
                    9 => _ = e.enter(),
                    10..=12 => _ = e.back(),
                    13 => _ = e.undo(),
                    14 => _ = e.redo(),
                    15 => _ = e.give_box(),
                    16 => _ = e.tick(r.below(30) as usize),
                    17 => e.go_to(r.below(3000) as usize, mark),
                    18 => e.point(r.below(60) as usize, r.below(200) as f32, mark),
                    19 => _ = e.cut().is_some_and(|s| e.insert(&s)),
                    20 => _ = e.find("간"),
                    21 => e.mark_word(),
                    _ => {
                        let way =
                            [Way::Left, Way::Right, Way::Up, Way::Down, Way::Home, Way::End, Way::First, Way::Last];
                        e.go(way[r.below(8) as usize], mark);
                    }
                }
                if r.below(3) == 0 {
                    e.lay(l);
                    let mut whole = Editor::new(LIMIT);
                    whole.set(e.text());
                    whole.lay(l);
                    assert_eq!(e.rows, whole.rows, "seed {seed}, step {i}");
                    let x = e.x_with(&letter, e.row_of(e.at), e.at);
                    assert!((0.0..=1200.0).contains(&x), "{x}");
                }
                assert!(e.text.is_char_boundary(e.at) && e.size <= MEMORY + 1000);
            }
            while e.undo() {}
            assert_eq!(e.text(), start, "seed {seed}");
        }
    }
    #[test]
    fn a_long_afternoon() {
        let mut e = Editor::new(LIMIT);
        let start = "처음에 있던 글. ".repeat(20);
        e.set(&start);
        let mut r = Rng::new(3);
        for i in 0..30_000 {
            if r.below(40) == 0 {
                e.go_to(r.below(e.text().len() as u32 + 1) as usize, false);
            }
            match r.below(9) {
                0 => _ = e.insert(" "),
                1 => _ = e.back(),
                n => _ = e.key(["ㄱ", "ㅏ", "ㄴ", "ㅣ", "o", "k", "ㅗ"][n as usize - 2]),
            }
            if i % 64 == 0 {
                e.lay(LINES);
            }
        }
        assert!(e.text().len() > 30_000 && e.gone && e.size <= MEMORY);
        let end = String::from(e.text());
        let mut n = 0;
        while e.undo() {
            n += 1;
        }
        assert_eq!(e.text(), start);
        while e.redo() {
            n -= 1;
        }
        assert_eq!((e.text() == end, n), (true, 0));
    }
    /// Hebrew and Arabic: the cursor stands where the next letter goes, the keys go where they point, the pen finds what it touches
    #[test]
    fn written_from_the_right() {
        let mut e = text("שלום\n[ ] של abc\nabc");
        let layout = Layout::Lines(Font::Body, 200);
        let x = |e: &Editor| e.x_with(&letter, e.row_of(e.at()), e.at());
        e.go(Way::First, false);
        e.fit_with(&letter, layout);
        assert_eq!(x(&e), 200.0, "at the right edge");
        for (way, at, to) in
            [(Way::Left, 2, 194.0), (Way::Left, 4, 188.0), (Way::Right, 2, 194.0), (Way::End, 8, 176.0)]
        {
            e.go(way, false);
            e.fit_with(&letter, layout);
            assert_eq!((e.at(), x(&e)), (at, to), "{way:?}");
        }
        // left again: over the end of the line, behind the box of the next one
        e.go(Way::Left, false);
        e.fit_with(&letter, layout);
        let edge = 200.0 - BOX as f32;
        assert_eq!((e.at(), x(&e)), (13, edge));
        assert!(e.on_box(1, edge + 1.0) && !e.on_box(1, 3.0) && !e.on_box(0, 199.0));
        // the pen, in both rows and on the Latin letters in between
        for (row, px, at) in [(0, 0.0, 8), (0, 200.0, 0), (0, 189.0, 4), (1, edge - 29.0, 19), (1, edge, 13)] {
            e.point(row, px, false);
            e.fit_with(&letter, layout);
            assert_eq!(e.at(), at, "{row} {px}");
        }
        // nothing has changed for the others
        e.point(2, 0.0, false);
        e.fit_with(&letter, layout);
        e.go(Way::Right, false);
        e.fit_with(&letter, layout);
        assert_eq!(x(&e), 6.0);
        // figures alone go with the language of the screens
        let mut e = text("12\nabc");
        e.right = true;
        e.fit_with(&letter, layout);
        assert_eq!((e.x_with(&letter, 0, 0), e.x_with(&letter, 0, 2), e.x_with(&letter, 1, 0)), (188.0, 200.0, 0.0));
        // letters in squares are put in from the right
        let mut e = text("של 12\n[ ] ab");
        e.right = true;
        e.fit_with(&letter, Layout::Squares(10));
        assert_eq!([0, 2, 4, 5, 7].map(|at| e.x_with(&letter, 0, at)), [10.0, 9.0, 8.0, 7.0, 6.0]);
        assert_eq!([9.5, 8.1, 0.0].map(|x| e.place_with(&letter, 0, x)), [0, 4, 7]);
        assert!(e.on_box(1, 0.5) && !e.from_right(1));
        // a long line: a row that begins with other letters runs as its line does
        let mut e = text("שלום abc של abc");
        e.fit_with(&letter, Layout::Lines(Font::Body, 40));
        assert!(e.rows() > 2);
        let r = e.row(1);
        assert!(e.text()[r.clone()].starts_with("abc") && e.printed(&r).starts_with('\u{200F}'));
    }
    #[test]
    fn a_full_paper_is_quick() {
        let mut e = Editor::new(LIMIT);
        e.set(&"한 줄이 끝나지 않는 글 ".repeat(2000));
        e.lay(LINES);
        assert!(e.rows() > 1500);
        // a key in the middle lays out a few rows only
        e.go_to(LIMIT / 2, false);
        e.lay(LINES);
        let asked = core::cell::Cell::new(0);
        e.key("ㄱ");
        e.fit_with(&|f, c| (asked.set(asked.get() + 1), letter(f, c)).1, LINES);
        assert!(asked.get() < 400, "{}", asked.get());
    }
}
