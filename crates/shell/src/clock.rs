// SPDX-License-Identifier: GPL-3.0-only
//! The timer and the alarm. They ring as long as the app runs, whatever page is open, with the lid closed and in the dark.
//! While one of them is set the console does not go to sleep; what the HOME menu hides cannot ring until it is back.
use alloc::vec::Vec;
use ft_base::{Date, Rd, Res, Wr};
use ft_view::model::{Clock, Wake};

const DAY: u64 = 86_400_000;
/// Whoever comes back so many milliseconds too late has missed it, and a bell would only be a riddle.
const LATE: u64 = 10 * 60_000;
/// Somebody wants to sleep a little longer.
const NAP: u64 = 5 * 60_000;
const ALARM: usize = Clock::Alarm as usize;
/// Place of the nap after the timer and the alarm
const NAPS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Due {
    /// Milliseconds since 1970 of the console's clock
    at: u64,
    song: bool,
    /// See `Wake::days`
    days: u8,
}
impl Due {
    /// The next one after `now` at the same time of day, if it comes again
    fn next(self, now: u64) -> Option<Due> {
        let on = |at: &u64| *at > now && self.days >> ((at / DAY + 4) % 7) & 1 == 1;
        let first = self.at + (now.saturating_sub(self.at) / DAY) * DAY;
        (0..9).map(|i| first + i * DAY).find(on).map(|at| Due { at, ..self })
    }
}
/// The console's clock counts seconds and goes on in its sleep; ours counts milliseconds and stands still then. This puts them
/// together: the date, to the millisecond.
#[derive(Default)]
pub struct Clocks {
    /// The date when our time began, in milliseconds
    zero: u64,
    now: u64,
    due: [Option<Due>; 3],
}
impl Clocks {
    /// Asked for with every frame: our milliseconds, and the date in whole seconds.
    pub fn look(&mut self, now: u64, date: &Date) {
        let second = date.seconds().max(0) as u64 * 1000;
        self.now = (self.zero + now).clamp(second, second + 999);
        self.zero = self.now.saturating_sub(now);
    }
    pub fn set(&mut self, which: Clock, wake: Option<Wake>) {
        if which == Clock::Alarm {
            self.due[NAPS] = None;
        }
        self.due[which as usize] = wake.and_then(|w| {
            let at = match which {
                Clock::Timer => self.now + w.at as u64,
                Clock::Alarm => {
                    let at = self.now / DAY * DAY + w.at as u64 % 1440 * 60_000;
                    at + if at <= self.now { DAY } else { 0 }
                }
            };
            let due = Due { at, song: w.song, days: if which == Clock::Alarm { w.days & 127 } else { 0 } };
            if due.days == 0 {
                Some(due)
            } else {
                Due { at: at.saturating_sub(DAY), ..due }.next(self.now)
            }
        });
    }
    /// The alarm that rings comes again in five minutes, beside the one that is set.
    pub fn nap(&mut self, song: bool) {
        self.due[NAPS] = Some(Due { at: self.now + NAP, song, days: 0 });
    }
    pub fn get(&self, which: Clock) -> Option<Wake> {
        // somebody who sleeps a little longer hears that one first
        let nap = self.due[NAPS].filter(|_| which == Clock::Alarm);
        let d = nap.or(self.due[which as usize])?;
        let at = match which {
            Clock::Timer => d.at.saturating_sub(self.now) as u32,
            Clock::Alarm => (d.at / 60_000 % 1440) as u32,
        };
        Some(Wake { at, song: d.song, days: d.days })
    }
    /// Milliseconds until one of them rings, if any is set
    pub fn left(&self) -> Option<u32> {
        self.due.iter().flatten().map(|d| d.at.saturating_sub(self.now).min(u32::MAX as u64) as u32).min()
    }
    /// The one that has to ring now. It is not set any more then, unless it comes every week.
    pub fn rings(&mut self) -> Option<(Clock, bool)> {
        for (which, i) in [(Clock::Timer, 0), (Clock::Alarm, ALARM), (Clock::Alarm, NAPS)] {
            let due = &mut self.due[i];
            if let Some(d) = due.filter(|d| d.at <= self.now) {
                *due = d.next(self.now);
                if self.now - d.at < LATE {
                    return Some((which, d.song));
                }
            }
        }
        None
    }
    pub fn write(&self) -> Vec<u8> {
        let mut w = Wr::new();
        for d in &self.due {
            let d = d.unwrap_or(Due { at: 0, song: false, days: 0 });
            w.u64(d.at).u8(d.song as u8 | d.days << 1);
        }
        w.data
    }
    /// What was set in an earlier run and is still to come
    pub fn read(&mut self, data: &[u8]) {
        let mut r = Rd::new(data);
        for due in &mut self.due {
            let mut one = || -> Res<Due> {
                let (at, more) = (r.u64le()?, r.u8()?);
                Ok(Due { at, song: more & 1 == 1, days: more >> 1 })
            };
            let ahead = |d: &Due| d.at > self.now && d.at - self.now <= if d.days > 0 { 8 * DAY } else { DAY };
            *due = one().ok().and_then(|d| match ahead(&d) {
                true => Some(d),
                false if d.at <= self.now => d.next(self.now),
                false => None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn date(ms: u64) -> Date {
        Date::from_seconds((ms / 1000) as i64)
    }
    const START: u64 = 20_000 * DAY + 23 * 3_600_000 + 640;
    fn at(ms: u32) -> Option<Wake> {
        Some(Wake { at: ms, song: false, days: 0 })
    }
    #[test]
    fn a_timer_goes_on_through_sleep_and_a_restart() {
        let mut c = Clocks::default();
        // our clock learns the milliseconds of the date within its first second
        for ms in (0..2_000).step_by(16) {
            c.look(ms, &date(START + ms));
        }
        c.set(Clock::Timer, at(90_000));
        c.look(12_000, &date(START + 12_000));
        let left = c.get(Clock::Timer).unwrap().at;
        assert!((79_980..=80_020).contains(&left), "{left}");
        // a minute of sleep, which our own time does not see
        c.look(12_016, &date(START + 72_016));
        assert!((18_900..=20_700).contains(&c.left().unwrap()));
        let mut later = Clocks::default();
        later.look(5, &date(START + 80_000));
        later.read(&c.write());
        assert!(later.rings().is_none() && later.get(Clock::Timer).is_some());
        later.look(5, &date(START + 95_000));
        assert_eq!(later.rings(), Some((Clock::Timer, false)));
        assert_eq!((later.rings(), later.left()), (None, None));
    }
    #[test]
    fn an_alarm_rings_the_next_time_it_is_so_late() {
        let mut c = Clocks::default();
        c.look(0, &date(START));
        for (min, hours) in [(23 * 60 + 1, 0), (7 * 60, 8), (23 * 60, 24), (0, 1)] {
            c.set(Clock::Alarm, at(min));
            assert_eq!(c.get(Clock::Alarm), at(min));
            assert_eq!((c.left().unwrap() + 60_000) / 3_600_000, hours, "{min}");
        }
        // nobody was there for eleven minutes
        c.look(0, &date(START + 3_600_000 + LATE + 60_000));
        assert_eq!((c.rings(), c.left()), (None, None));
    }
    #[test]
    fn some_days_of_the_week_and_a_nap() {
        let mut c = Clocks::default();
        // 20,000 days after the first Thursday it is a Friday, eleven in the evening
        c.look(0, &date(START));
        let week = Wake { at: 7 * 60, song: true, days: 0b0101010 };
        c.set(Clock::Alarm, Some(week));
        let seven = START - 23 * 3_600_000 - 640 + 7 * 3_600_000;
        assert_eq!(c.left().map(u64::from), Some(seven + 3 * DAY - START + 640), "Monday");
        let mut later = Clocks::default();
        later.look(9, &date(seven + 3 * DAY + 100));
        later.read(&c.write());
        assert_eq!((later.get(Clock::Alarm), later.left()), (Some(week), Some(2 * DAY as u32)), "it was missed");
        c.look(9, &date(seven + 3 * DAY));
        assert_eq!(c.rings(), Some((Clock::Alarm, true)));
        assert_eq!((c.get(Clock::Alarm), c.left()), (Some(week), Some(2 * DAY as u32)), "Wednesday");
        c.nap(true);
        assert_eq!((c.left(), c.get(Clock::Alarm).map(|w| w.at)), (Some(NAP as u32), Some(7 * 60 + 5)));
        c.look(9 + NAP, &date(seven + 3 * DAY + NAP));
        assert_eq!((c.rings(), c.rings()), (Some((Clock::Alarm, true)), None));
        assert_eq!(c.get(Clock::Alarm), Some(week));
        c.nap(true);
        c.set(Clock::Alarm, None);
        assert_eq!(c.left(), None);
    }
    #[test]
    fn whatever_the_file_says() {
        let mut c = Clocks::default();
        c.look(0, &date(START));
        for data in [&[][..], &[1; 5], &[0; 18], &[0xFF; 18], &[7; 9]] {
            c.read(data);
            assert_eq!(c.left(), None);
        }
    }
}
