// SPDX-License-Identifier: MIT
//! The wall clock. For showing and for history only: owners set it back and forth, so nothing that plays may depend on it.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: u16,
    /// 1 to 12
    pub month: u8,
    /// 1 to 31
    pub day: u8,
    pub hour: u8,
    pub min: u8,
    pub sec: u8,
}
impl Date {
    /// Days since 1970-01-01.
    pub fn days(&self) -> i32 {
        let (y, m) = (self.year as i32 - (self.month <= 2) as i32, self.month as i32);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + self.day as i32 - 1;
        era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
    }
    /// 0 is Sunday.
    pub fn weekday(&self) -> u8 {
        (self.days() + 4).rem_euclid(7) as u8
    }
    /// Seconds since 1970-01-01 00:00 of the same clock.
    pub fn seconds(&self) -> i64 {
        self.days() as i64 * 86_400 + self.hour as i64 * 3600 + self.min as i64 * 60 + self.sec as i64
    }
    pub fn from_seconds(s: i64) -> Date {
        let (day, t) = (s.div_euclid(86_400) as i32, s.rem_euclid(86_400));
        let z = day + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        Date {
            year: (yoe + era * 400 + (m <= 2) as i32) as u16,
            month: m as u8,
            day: (doy - (153 * mp + 2) / 5 + 1) as u8,
            hour: (t / 3600) as u8,
            min: (t / 60 % 60) as u8,
            sec: (t % 60) as u8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_days() {
        let d = Date { year: 2026, month: 12, day: 24, hour: 23, min: 59, sec: 58 };
        assert_eq!((d.days(), d.weekday()), (20_811, 4));
        assert_eq!(Date { year: 1970, month: 1, day: 1, ..Default::default() }.seconds(), 0);
        assert_eq!(
            Date::from_seconds(d.seconds() + 2),
            Date { year: 2026, month: 12, day: 25, hour: 0, min: 0, sec: 0 }
        );
    }
    #[test]
    fn there_and_back() {
        for n in (-20_000i64..60_000).step_by(17) {
            let s = n * 86_400 + 12_345;
            if n > -719_000 {
                assert_eq!(Date::from_seconds(s).seconds(), s);
            }
        }
    }
}
