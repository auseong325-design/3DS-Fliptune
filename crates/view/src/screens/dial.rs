// SPDX-License-Identifier: MIT
//! The keys of a jukebox: a touch on the number printed on a row brings the letters A to K in place of the list, then the digits
//! 1 to 9, and the finished number chooses its row. It plays nothing. A list with more than 99 rows is counted in groups, and
//! the keys belong to the group of the row that was touched, so a number never means two things.
use super::*;

/// Rows with a number of their own
pub const GROUP: u32 = 99;
const DIGITS: u32 = 9;
pub const LETTERS: [&str; 11] = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K"];
pub const NUMBERS: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];

/// The number of a row, counted without the way up
pub fn number(row: u32) -> [u8; 2] {
    let i = (row % GROUP) as u8;
    [b'A' + i / DIGITS as u8, b'1' + i % DIGITS as u8]
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dial {
    /// The list the keys belong to and how many rows it had
    shelf: Shelf,
    n: u32,
    pub group: u32,
    pub letter: Option<u32>,
}
impl Dial {
    pub fn names(&self) -> &'static [&'static str] {
        if self.letter.is_some() {
            &NUMBERS
        } else {
            &LETTERS
        }
    }
    pub fn groups(&self) -> u32 {
        self.n.div_ceil(GROUP)
    }
    /// The first row that this key stands for
    fn row(&self, key: u32) -> u32 {
        self.group * GROUP + self.letter.map_or(key * DIGITS, |l| l * DIGITS + key)
    }
    pub fn there(&self, key: u32) -> bool {
        self.row(key) < self.n
    }
    /// Two rows of keys, each in the middle of the field of the list
    pub fn place(&self, field: Rect, key: u32) -> Rect {
        let all = self.names().len() as u32;
        let first = all.div_ceil(2);
        let (w, h) = (libm::floorf(field.w / 6.0), libm::floorf(field.h / 2.0).min(60.0));
        let (line, i, n) = if key < first { (0.0, key, first) } else { (1.0, key - first, all - first) };
        let x = field.x + libm::floorf((field.w - w * n as f32) / 2.0);
        Rect::new(x + w * i as f32, field.y + libm::floorf(field.h / 2.0 - h) + h * line, w, h)
    }
}
impl Screens {
    /// The rows on this page have numbers
    pub fn numbered(&self) -> bool {
        self.page == Page::Shelf && self.theme.way() == Way::Jukebox
    }
    pub(super) fn open_dial(&mut self, m: &dyn Model, row: u32) {
        let rows = self.rows(m);
        if let Some(i) = row.checked_sub(rows.ups()) {
            self.sound(Touch::Open);
            self.dial = Some(Dial { shelf: rows.shelf, n: m.rows(rows.shelf), group: i / GROUP, letter: None });
        }
    }
    /// The keys go when they do not fit the list any more.
    pub(super) fn fit_dial(&mut self, m: &dyn Model) {
        let shelf = self.rows(m).shelf;
        self.dial = self.dial.filter(|d| self.numbered() && d.shelf == shelf && d.n == m.rows(shelf));
    }
    pub(super) fn dial_things(&self, m: &dyn Model, d: &Dial, f: &mut dyn FnMut(Thing, Rect)) {
        let field = self.field(m).0;
        f(Thing::Dialled, Rect { y: at::PAPER.y, h: at::PAPER.h, ..at::PAPER });
        (0..d.names().len() as u32).for_each(|k| f(Thing::Dial(k as u8), d.place(field, k)));
    }
    pub(super) fn press_dial(&mut self, m: &dyn Model, key: u32) {
        let Some(d) = &mut self.dial else { return };
        if !d.there(key) {
            return self.sound(Touch::Stop);
        }
        if d.letter.is_none() {
            d.letter = Some(key);
            return self.sound(Touch::Press);
        }
        let row = d.row(key) + Rows::new(m, d.shelf).ups();
        self.dial = None;
        self.list.choose(row, true);
        self.sound(Touch::On);
    }
    /// The letter is taken back, then the keys.
    pub(super) fn undial(&mut self) {
        self.sound(Touch::Close);
        self.dial = self.dial.filter(|d| d.letter.is_some()).map(|d| Dial { letter: None, ..d });
    }
    /// B goes back, to the side are the other groups. False: the button is for somebody else.
    pub(super) fn keys_on_dial(&mut self) -> bool {
        let k = self.hand.keys;
        let Some(d) = &mut self.dial else { return false };
        let by = k.again.has(Keys::RIGHT) as i32 - k.again.has(Keys::LEFT) as i32;
        if k.down.has(Keys::B) {
            self.undial();
        } else if by != 0 {
            let to = d.group as i32 + by;
            let there = (0..d.groups() as i32).contains(&to);
            if there {
                (d.group, d.letter) = (to as u32, None);
            }
            self.sound(if there { Touch::Row } else { Touch::Stop });
        }
        !k.down.has(Keys::X | Keys::Y)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_number_once() {
        let all: Vec<_> = (0..GROUP).map(number).collect();
        assert_eq!((&all[0], &all[8], &all[9], &all[98]), (b"A1", b"A9", b"B1", b"K9"));
        assert!((1..all.len()).all(|i| !all[..i].contains(&all[i])));
        for (n, group) in [(1, 0), (99, 0), (100, 1), (20_000, 202)] {
            let mut rows = vec![];
            for letter in 0..11 {
                let d = Dial { shelf: Shelf::Songs, n, group, letter: None };
                let some = d.there(letter);
                let d = Dial { letter: Some(letter), ..d };
                let digits: Vec<_> = (0..9).filter(|&k| d.there(k)).collect();
                assert_eq!(some, !digits.is_empty(), "a letter leads somewhere");
                for k in digits {
                    assert_eq!(
                        number(d.row(k)),
                        [LETTERS[letter as usize].as_bytes()[0], NUMBERS[k as usize].as_bytes()[0]]
                    );
                    rows.push(d.row(k));
                }
            }
            assert_eq!(rows, (group * GROUP..n.min((group + 1) * GROUP)).collect::<Vec<_>>());
        }
    }
}
