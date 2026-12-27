// SPDX-License-Identifier: GPL-3.0-only
//! Days: the months of a calendar, public holidays, how long it still takes
use alloc::{string::String, vec::Vec};
use ft_base::Date;
use ft_view::words::Words;

pub const FIRST: u16 = 1950;
pub const LAST: u16 = 2150;

pub fn day(year: u16, month: u8, day: u8) -> Date {
    Date { year, month, day, ..Date::default() }
}
pub fn only(d: &Date) -> Date {
    day(d.year, d.month, d.day)
}
/// 0 is Sunday; the first of January 1970 was a Thursday.
fn day_of_week(days: i32) -> i32 {
    (days + 4).rem_euclid(7)
}
pub fn long(year: u16, month: u8) -> u8 {
    let (y, m) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    (day(y, m, 1).days() - day(year, month, 1).days()) as u8
}
/// So many days later, within the years that the calendar has
pub fn later(d: &Date, days: i32) -> Date {
    let end = day(LAST, 12, 31).days();
    let n = (d.days() + days).clamp(day(FIRST, 1, 1).days(), end);
    Date::from_seconds(n as i64 * 86_400)
}
/// The same day so many months later, or the last one of that month
pub fn months_later(d: &Date, months: i32) -> Date {
    let n = (d.year as i32 * 12 + d.month as i32 - 1 + months).clamp(FIRST as i32 * 12, LAST as i32 * 12 + 11);
    let (y, m) = ((n / 12) as u16, (n % 12 + 1) as u8);
    day(y, m, d.day.min(long(y, m)))
}
/// `D-2`, `in 2 days`; `D-Day`, `Today`; `D+100`, `100 days ago`
pub fn until(d: &Date, today: &Date, w: &Words) -> String {
    match d.days() - today.days() {
        // tr: beside a birthday or another day that is waited for: it is today
        0 => w.tr("D-Day", "Today").into(),
        // tr: {0} days until a birthday or another day that is waited for; short
        n if n > 0 => w.trn("D-{0}", "in {0} day|in {0} days", n as u32),
        // tr: so long ago was a day that is remembered; short
        n => w.trn("D+{0}", "{0} day ago|{0} days ago", -n as u32),
    }
}
/// `12/28` in the order of the language, and the year where it is another one
pub fn short(d: &Date, today: &Date, w: &Words) -> String {
    if d.year == today.year || d.year == 0 {
        // tr: a short date in the usual order and with the usual signs; {0}: number of the month, {1}: day
        w.trf("{0}/{1}", "{0}/{1}", &[&d.month, &d.day])
    } else {
        // tr: a short date with its year; {0}: number of the month, {1}: day, {2}: year
        w.trf("{2}/{0}/{1}", "{0}/{1}/{2}", &[&d.month, &d.day, &d.year])
    }
}
/// In Korean and English: only Korean screens and consoles show them
type Names = [&'static str; 2];
/// Month, day, a public holiday since, moves to the next day of work when it falls on a weekend since, and its names
type Holiday = (u8, u8, u16, u16, Names);
const NEVER: u16 = u16::MAX;
/// Those of Korea that follow the sun
const HOLIDAYS: [Holiday; 10] = [
    (1, 1, 1950, NEVER, ["신정", "New Year's Day"]),
    (3, 1, 1950, 2022, ["삼일절", "Independence Day, Korea"]),
    (5, 1, 2026, 2026, ["노동절", "Labour Day, Korea"]),
    (5, 5, 1975, 2015, ["어린이날", "Children's Day, Korea"]),
    (6, 6, 1956, NEVER, ["현충일", "Memorial Day, Korea"]),
    (7, 17, 2026, 2026, ["제헌절", "Constitution Day, Korea"]),
    (8, 15, 1950, 2021, ["광복절", "Liberation Day, Korea"]),
    (10, 3, 1950, 2021, ["개천절", "Foundation Day, Korea"]),
    (10, 9, 2013, 2021, ["한글날", "Hangul Day, Korea"]),
    (12, 25, 1950, 2023, ["성탄절", "Christmas"]),
];
/// Those that follow the moon, from 1989, when they became three days, to 2060: new year in days from 20 January, Buddha's
/// birthday from 27 April, Chuseok from 6 September. Reckoned from the new moons and the places of the sun at 135 degrees east.
#[rustfmt::skip]
const MOON: [[u8; 3]; 72] = [
    [17, 15, 8], [7, 5, 27], [26, 24, 16], [15, 13, 5], [3, 31, 24], [21, 21, 14], [11, 10, 3], [30, 27, 21],
    [19, 17, 10], [8, 6, 29], [27, 25, 18], [16, 14, 6], [4, 4, 25], [23, 22, 15], [12, 11, 5], [2, 29, 22],
    [20, 18, 12], [9, 8, 30], [29, 27, 19], [18, 15, 8], [6, 5, 27], [25, 24, 16], [14, 13, 6], [3, 31, 24],
    [21, 20, 13], [11, 9, 2], [30, 28, 21], [19, 17, 9], [8, 6, 28], [27, 25, 18], [16, 15, 7], [5, 3, 25],
    [23, 22, 15], [12, 11, 4], [2, 30, 23], [21, 18, 11], [9, 8, 30], [28, 27, 19], [18, 16, 9], [7, 5, 27],
    [24, 23, 16], [14, 12, 6], [3, 31, 25], [22, 19, 13], [11, 9, 2], [30, 28, 21], [19, 18, 10], [8, 6, 28],
    [26, 25, 18], [15, 14, 7], [4, 3, 26], [23, 21, 15], [12, 10, 4], [2, 29, 22], [21, 19, 11], [10, 8, 29],
    [28, 27, 19], [17, 16, 9], [6, 5, 28], [25, 23, 16], [13, 12, 5], [3, 31, 24], [22, 20, 13], [12, 9, 1],
    [30, 28, 20], [19, 18, 10], [8, 7, 29], [26, 25, 18], [15, 14, 7], [4, 3, 26], [23, 22, 15], [13, 10, 3],
];
const BY_MOON: u16 = 1989;

/// The public holidays of a year, the one before it and the one after it
#[derive(Default)]
pub struct Holidays {
    year: u16,
    days: Vec<(i32, Names)>,
}
impl Holidays {
    /// `korea`: whether anybody here has a day off then
    pub fn look(&mut self, year: u16, korea: bool) {
        let year = if korea { year } else { 0 };
        if self.year != year {
            self.year = year;
            self.days.clear();
            if korea {
                (year - 1..=year + 1).for_each(|y| self.add(y));
            }
        }
    }
    pub fn on(&self, d: &Date) -> Option<Names> {
        let n = d.days();
        self.days.iter().find(|h| h.0 == n).map(|h| h.1)
    }
    fn add(&mut self, year: u16) {
        // day, moves away from a Saturday and from a Sunday, names
        let mut all: Vec<(i32, bool, bool, Names)> = HOLIDAYS
            .iter()
            .filter(|h| year >= h.2)
            .map(|h| (day(year, h.0, h.1).days(), year >= h.3, year >= h.3, h.4))
            .collect();
        if let Some(m) = year.checked_sub(BY_MOON).and_then(|n| MOON.get(n as usize)) {
            let at = |month, d, n: u8| day(year, month, d).days() + n as i32;
            for (at, name, around) in [
                (at(1, 20, m[0]), ["설날", "Lunar New Year"], ["설날 연휴", "Lunar New Year holiday"]),
                (at(9, 6, m[2]), ["추석", "Chuseok"], ["추석 연휴", "Chuseok holiday"]),
            ] {
                let n = [(-1, around), (0, name), (1, around)];
                all.extend(n.map(|(by, name)| (at + by, false, year >= 2014, name)));
            }
            all.push((at(4, 27, m[1]), year >= 2023, year >= 2023, ["부처님오신날", "Buddha's Birthday"]));
        }
        all.sort_by_key(|h| h.0);
        let first = self.days.len();
        self.days.extend(all.iter().map(|h| (h.0, h.3)));
        for (i, h) in all.iter().enumerate() {
            // two on one day count once
            let other = i > 0 && all[i - 1].0 == h.0;
            let moves = match day_of_week(h.0) {
                _ if other => h.2 || all[i - 1].2,
                6 => h.1,
                0 => h.2,
                _ => false,
            };
            if moves {
                let taken = |n: &i32| matches!(day_of_week(*n), 0 | 6) || self.days[first..].iter().any(|d| d.0 == *n);
                if let Some(n) = (h.0 + 1..h.0 + 15).find(|n| !taken(n)) {
                    self.days.push((n, ["대체공휴일", "Day in lieu, Korea"]));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_view::words::KOREAN;
    #[test]
    fn days() {
        assert_eq!([long(2024, 2), long(2026, 2), long(2026, 12), long(2100, 2)], [29, 28, 31, 28]);
        assert_eq!(months_later(&day(2026, 1, 31), 1), day(2026, 2, 28));
        assert_eq!(months_later(&day(2026, 1, 31), -1), day(2025, 12, 31));
        assert_eq!(later(&day(2150, 12, 31), 5), day(2150, 12, 31));
        assert_eq!((later(&day(1970, 1, 3), -7), later(&day(1950, 1, 3), -7)), (day(1969, 12, 27), day(1950, 1, 1)));
        assert_eq!((day(1950, 6, 25).weekday(), months_later(&day(1970, 1, 31), -11)), (0, day(1969, 2, 28)));
        assert_eq!(until(&day(2026, 12, 25), &day(2026, 12, 24), &KOREAN), "D-1");
        assert_eq!(until(&day(2026, 9, 15), &day(2026, 12, 24), &KOREAN), "D+100");
    }
    #[test]
    fn holidays() {
        let mut h = Holidays::default();
        let mut name = |y, m, d| {
            h.look(y, true);
            h.on(&day(y, m, d)).map(|n| n[0])
        };
        let lieu = Some("대체공휴일");
        assert_eq!(name(2026, 8, 15), Some("광복절"));
        assert_eq!((name(2026, 8, 17), name(2020, 8, 17)), (lieu, None), "a Saturday in both years");
        assert_eq!((name(2027, 1, 2), name(2012, 10, 9)), (None, None));
        // by the moon
        for (y, m, d) in [(2024, 2, 10), (2025, 1, 29), (2026, 2, 17), (2027, 2, 7), (1997, 2, 8), (2030, 2, 3)] {
            assert_eq!(name(y, m, d), Some("설날"), "{y}");
        }
        for (y, m, d) in [(2023, 9, 29), (2024, 9, 17), (2025, 10, 6), (2026, 9, 25), (2027, 9, 15), (2033, 9, 8)] {
            assert_eq!(name(y, m, d), Some("추석"), "{y}");
        }
        for (y, m, d) in [(2023, 5, 27), (2024, 5, 15), (2026, 5, 24), (2033, 5, 6)] {
            assert_eq!(name(y, m, d), Some("부처님오신날"), "{y}");
        }
        // on a Sunday, on a Saturday, and two on one day
        let moved =
            [(2014, 9, 10), (2025, 10, 8), (2027, 2, 9), (2023, 5, 29), (2025, 5, 6), (2028, 10, 5), (2026, 5, 25)];
        moved.into_iter().for_each(|(y, m, d)| assert_eq!(name(y, m, d), lieu, "{y}"));
        assert_eq!((name(2012, 9, 30), name(2012, 10, 2)), (Some("추석"), None), "moved only since 2014");
        assert_eq!((name(2025, 10, 9), name(2061, 1, 21)), (Some("한글날"), None));
        // the year before and the one after, for a week that lies in both
        h.look(2026, true);
        assert!(h.on(&day(2027, 1, 1)).is_some() && h.on(&day(2025, 12, 25)).is_some());
    }
}
