// SPDX-License-Identifier: GPL-3.0-only
//! The LCD service accepts work asynchronously. A successful request is not a reading.
//! Keep drawing and handling input between retries, including when status is unavailable.
use alloc::{format, string::String};

pub const UPPER: u8 = 1;
pub const LOWER: u8 = 2;
pub const BOTH: u8 = 3;
const PANEL: u8 = 4;
const BUSY: u8 = 8;
const FAILED: u8 = 128;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Reply {
    pub request: u32,
    pub reply: u32,
    pub result: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Confirmed,
    Unverified,
    Failed,
}

/// The console, as far as its lights go. Below 0: the order was not even taken down.
pub trait Lamps {
    fn order(&mut self, on: u8, off: u8) -> i32;
    /// The screens as a whole, not only their lights: the way the console itself goes when it wakes
    fn whole(&mut self) -> i32;
    /// Which are lit, with `BUSY` and `FAILED`, and the number of the trouble. `None`: it does not say, or somebody else is asking
    fn say(&mut self, reply: &mut Reply) -> Option<(u8, i32)>;
}

/// For the page of numbers
#[derive(Clone, Copy, Default)]
pub struct Tally {
    /// Wishes that came true, milliseconds until then, all together and at most
    pub changes: u32,
    pub sum: u32,
    pub most: u32,
    /// Orders that had to be given once more, and those that were not even taken down, with the last number of the console for that
    pub again: u32,
    pub refused: (u32, i32),
    /// Lights that went out by themselves, and those that came on in the dark
    pub fell: [u32; 2],
    /// The last word of the console, and the number that came with it
    pub said: Option<(u8, i32)>,
    pub query: Reply,
    pub missing: u32,
    pub unverified: u32,
    pub whole: u32,
    pub errors: u32,
}

pub struct Lights {
    /// The wish, since when, and how many orders it has taken. All times in milliseconds
    to: u8,
    since: u64,
    orders: u32,
    /// A matching, idle report is the only way to set confirmed.
    confirmed: bool,
    accepted: u32,
    /// A queued OFF can still look like ON just before the service sets its busy flag.
    pending_off: u8,
    unverified: bool,
    /// An original 2DS reports only the lower lamp. A New 2DS XL has two.
    mask: u8,
    order_at: u64,
    look_at: u64,
    /// Looks since it was sure
    rests: u32,
    late: bool,
    news: String,
    tally: Tally,
}
const WAITS: [u64; 6] = [60, 60, 120, 250, 500, 1000];
const PATIENCE: u64 = 500;
const LATE: u64 = 1000;
const LINES: u32 = 3;

impl Lights {
    pub fn new(single: bool) -> Self {
        Self {
            to: BOTH,
            since: u64::MAX,
            orders: 0,
            confirmed: false,
            accepted: 0,
            pending_off: 0,
            unverified: false,
            mask: if single { LOWER } else { BOTH },
            order_at: 0,
            look_at: 0,
            rests: 0,
            late: false,
            news: String::new(),
            tally: Tally::default(),
        }
    }
    /// Invalidate assumptions when the OS has used the screens or the requested mask changes.
    pub fn forget(&mut self, now: u64) {
        (self.since, self.orders, self.accepted, self.rests) = (now, 0, 0, 0);
        (self.confirmed, self.unverified, self.late) = (false, false, false);
        (self.order_at, self.look_at) = (now, now);
    }
    pub fn begins(&self, to: u8) -> bool {
        to & !self.to != 0
    }
    /// One turn on the main thread. Never sleep here, even with the lid closed.
    pub fn turn(&mut self, to: u8, now: u64, lamps: &mut impl Lamps) {
        if to != self.to || self.since == u64::MAX {
            self.to = to;
            self.forget(now);
        }
        if now < self.look_at {
            return;
        }
        let mut said = lamps.say(&mut self.tally.query);
        if let Some((flags, rc)) = said {
            self.tally.said = said;
            if rc < 0 && flags & FAILED == 0 {
                // A failed query has no trustworthy state. Keep using the masked power commands.
                self.tally.errors += 1;
                said = None;
            }
        }
        let mut panel_off = false;
        let mut wrong = self.mask;
        match said {
            Some((flags, _)) => {
                if flags & (BUSY | FAILED) != 0 {
                    // A pending OFF can still report both lamps lit. Do not race it with another command.
                    if self.confirmed || self.unverified {
                        self.forget(now);
                    }
                    if flags & FAILED != 0 {
                        self.tally.errors += 1;
                    }
                    self.warn(now);
                    self.look_at = now + if self.late { 250 } else { 10 };
                    return;
                }
                panel_off = to != 0 && flags & PANEL == 0;
                wrong = ((flags ^ to) | (self.pending_off & to)) & self.mask;
                if !panel_off && wrong == 0 {
                    if !self.confirmed {
                        self.came_true(now);
                    }
                    self.look_at = now + self.rest();
                    self.rests = self.rests.saturating_add(1);
                    return;
                }
                if self.confirmed {
                    self.changed_by_itself(if panel_off { to } else { wrong });
                    self.forget(now);
                } else if self.unverified {
                    self.forget(now);
                }
            }
            None => {
                self.tally.missing += 1;
                // A missing report is never a confirmation. With no readback at all, repeat an ON
                // once in case it crossed the previous OFF, then check at the ordinary idle rate.
                if self.confirmed || self.unverified {
                    let early = self.unverified && self.tally.said.is_some() && now < self.since + LATE;
                    self.look_at = now + if early { 100 } else { self.rest() };
                    self.rests = self.rests.saturating_add(1);
                    return;
                }
                if self.accepted >= if to == 0 { 1 } else { 2 } {
                    self.unverified = true;
                    self.tally.unverified += 1;
                    self.look_at = now + 250;
                    return;
                }
            }
        }
        self.warn(now);
        if now < self.order_at {
            return;
        }
        // Repair a powered-down panel, or three acknowledged but ineffective wake requests.
        // The first escalation fits inside the HOME handoff. Never power the panel down here.
        let whole = panel_off || (to == BOTH && said.is_some() && self.accepted % 4 == 3);
        let answer = if whole {
            self.tally.whole += 1;
            lamps.whole()
        } else {
            lamps.order(to & wrong, !to & wrong)
        };
        if answer >= 0 {
            self.pending_off = if whole { 0 } else { (self.pending_off & !to) | (!to & wrong) };
        }
        self.record(answer, now);
    }
    fn warn(&mut self, now: u64) {
        if !self.late && now >= self.since + LATE {
            self.late = true;
            let word = self.word();
            self.tell(format!("lights: {} is wished, {word} after {} orders", self.to, self.orders));
        }
    }
    fn record(&mut self, answer: i32, now: u64) {
        if answer < 0 {
            self.tally.refused = (self.tally.refused.0 + 1, answer);
        } else {
            self.accepted += 1;
        }
        self.tally.again += u32::from(self.orders > 0);
        self.order_at = now + WAITS[(self.orders as usize).min(WAITS.len() - 1)];
        self.orders += 1;
        self.look_at = now + 5;
    }
    /// APT wants the sleep reply now. Leave the OS a single wake request, without waiting under the lid.
    pub fn sleep(&mut self, now: u64, lamps: &mut impl Lamps) {
        self.to = BOTH;
        self.forget(now);
        let answer = lamps.order(self.mask, 0);
        if answer >= 0 {
            self.pending_off = 0;
        }
        self.record(answer, now);
    }
    /// Milliseconds until the next look when all is as wished. Lit, a mistake would be seen; in the dark it only costs the battery,
    /// and the console may light the screens once more when the lid has just been closed.
    fn rest(&self) -> u64 {
        match (self.to, self.rests) {
            (0, 0) => 1000,
            (0, 1) => 3000,
            (0, _) => 30_000,
            _ => 2000,
        }
    }
    fn came_true(&mut self, now: u64) {
        (self.confirmed, self.unverified, self.rests) = (true, false, 0);
        self.pending_off = 0;
        let ms = now.saturating_sub(self.since).min(u32::MAX as u64) as u32;
        if self.orders > 0 {
            self.tally.changes += 1;
            self.tally.sum = self.tally.sum.saturating_add(ms);
            self.tally.most = self.tally.most.max(ms);
        }
        if self.late {
            self.tell(format!("lights: {} after {ms} ms and {} orders", self.to, self.orders));
        }
    }
    fn changed_by_itself(&mut self, wrong: u8) {
        let n = &mut self.tally.fell[usize::from(self.to & wrong == 0)];
        *n += 1;
        if *n <= LINES {
            let word = self.word();
            self.tell(format!("lights: {} was so, and {word}", self.to));
        }
    }
    fn word(&self) -> String {
        let mut word = match self.tally.said {
            Some((s, why)) => format!("the console says {s:02x} ({why:x})"),
            None => "the console says nothing".into(),
        };
        if self.tally.refused.0 > 0 {
            word.push_str(&format!(", has refused {} times ({:x})", self.tally.refused.0, self.tally.refused.1));
        }
        word
    }
    fn tell(&mut self, line: String) {
        if !self.news.is_empty() {
            self.news.push_str("; ");
        }
        self.news.push_str(&line);
    }
    /// For the log, once
    pub fn news(&mut self) -> Option<String> {
        (!self.news.is_empty()).then(|| core::mem::take(&mut self.news))
    }
    pub fn tally(&self) -> Tally {
        self.tally
    }
    /// APT cannot wait indefinitely, even when the application's clock has stopped.
    pub fn both(&mut self, lamps: &mut impl Lamps, now: impl Fn() -> u64, pause: impl Fn()) -> Outcome {
        self.forget(now());
        let end = now() + PATIENCE;
        for n in 0..=100 {
            self.turn(BOTH, now(), lamps);
            if self.confirmed {
                return Outcome::Confirmed;
            }
            if self.unverified && self.tally.said.is_none() {
                return Outcome::Unverified;
            }
            if now() >= end || n == 100 {
                break;
            }
            pause();
        }
        if self.unverified {
            Outcome::Unverified
        } else {
            Outcome::Failed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;
    use core::cell::Cell;

    /// A console in a time of its own
    struct Fake<'a> {
        now: &'a Cell<u64>,
        lit: u8,
        /// What it has taken down and when it will be done with it
        due: Vec<(u64, u8, u8)>,
        slow: u64,
        /// It says yes to so many orders and does nothing.
        deaf: u32,
        /// Only the way over the whole screens still works.
        only_whole: bool,
        refuses: bool,
        silent: bool,
        fails: bool,
        report: Option<(u8, i32)>,
        /// One light for both screens, which it calls the lower one
        single: bool,
        orders: Vec<(u64, u8, u8)>,
        wholes: u32,
        looks: u32,
    }
    impl<'a> Fake<'a> {
        fn new(now: &'a Cell<u64>) -> Fake<'a> {
            Fake {
                now,
                lit: BOTH,
                due: Vec::new(),
                slow: 40,
                deaf: 0,
                only_whole: false,
                refuses: false,
                silent: false,
                fails: false,
                report: None,
                single: false,
                orders: Vec::new(),
                wholes: 0,
                looks: 0,
            }
        }
        fn works(&mut self) {
            while let Some(&(_, on, off)) = self.due.first().filter(|d| d.0 <= self.now.get()) {
                self.due.remove(0);
                self.lit = (self.lit | on) & !off;
            }
        }
        fn takes(&mut self, on: u8, off: u8) -> i32 {
            if self.refuses {
                return -1;
            }
            if self.deaf > 0 || self.fails {
                self.deaf = self.deaf.saturating_sub(1);
            } else if self.single {
                self.due.push((
                    self.now.get() + self.slow,
                    if on & LOWER != 0 { BOTH } else { 0 },
                    if off & LOWER != 0 { BOTH } else { 0 },
                ));
            } else {
                self.due.push((self.now.get() + self.slow, on, off));
            }
            0
        }
    }
    impl Lamps for Fake<'_> {
        fn order(&mut self, on: u8, off: u8) -> i32 {
            assert!(on & off == 0 && on | off != 0 && on | off <= BOTH, "{on} {off}");
            self.orders.push((self.now.get(), on, off));
            if self.only_whole {
                return 0;
            }
            self.takes(on, off)
        }
        fn whole(&mut self) -> i32 {
            self.wholes += 1;
            self.takes(BOTH, 0)
        }
        fn say(&mut self, _: &mut Reply) -> Option<(u8, i32)> {
            self.works();
            self.looks += 1;
            if let Some(report) = self.report {
                return Some(report);
            }
            let lit = if self.single { self.lit & LOWER } else { self.lit };
            let busy = if self.due.is_empty() { 0 } else { BUSY };
            let failed = if self.fails { FAILED } else { 0 };
            (!self.silent).then_some((lit | 4 | busy | failed, if self.fails { -5 } else { 0 }))
        }
    }
    /// So many milliseconds with one wish, a look every 16 lit and every 30 in the dark
    fn go(l: &mut Lights, f: &mut Fake, to: u8, ms: u64) {
        let end = f.now.get() + ms;
        while f.now.get() < end {
            l.turn(to, f.now.get(), f);
            f.now.set(f.now.get() + if to == 0 { 30 } else { 16 });
        }
        f.works();
    }

    #[test]
    fn one_order_for_each_change_and_none_for_what_is_so_already() {
        let now = Cell::new(1000);
        let (mut l, mut f) = (Lights::new(false), Fake::new(&now));
        go(&mut l, &mut f, BOTH, 10_000);
        assert!(f.orders.is_empty() && f.looks < 8, "{:?} {}", f.orders, f.looks);
        for (to, on, off) in
            [(UPPER, 0, LOWER), (0, 0, UPPER), (BOTH, BOTH, 0), (0, 0, BOTH), (UPPER, UPPER, 0), (BOTH, LOWER, 0)]
        {
            f.orders.clear();
            let begins = l.begins(to);
            assert_eq!(begins, on != 0);
            go(&mut l, &mut f, to, 3000);
            assert_eq!((f.lit, f.orders.len()), (to, 1));
            assert_eq!((f.orders[0].1, f.orders[0].2), (on, off));
            assert!(!l.begins(to));
        }
        let t = l.tally();
        assert_eq!((t.changes, t.again, t.fell, l.news()), (6, 0, [0; 2], None));
        assert!((40..80).contains(&t.most), "{}", t.most);
    }
    #[test]
    fn a_yes_that_nothing_comes_of_is_not_believed() {
        let now = Cell::new(1000);
        let (mut l, mut f) = (Lights::new(false), Fake::new(&now));
        go(&mut l, &mut f, 0, 60_000);
        f.deaf = 3;
        let since = now.get();
        go(&mut l, &mut f, BOTH, 1500);
        assert_eq!((f.lit, f.orders.last().unwrap().1), (BOTH, BOTH));
        assert!(f.orders.last().unwrap().0 - since < 300);
        assert_eq!((l.tally().again, l.news()), (3, None));
        // and the way over the whole screens if the short one is no way any more
        go(&mut l, &mut f, 0, 60_000);
        f.wholes = 0;
        f.only_whole = true;
        go(&mut l, &mut f, BOTH, 4000);
        assert_eq!((f.lit, f.wholes), (BOTH, 1));
        assert!(l.confirmed && l.news().is_none());
    }
    #[test]
    fn slow_ones_are_waited_for() {
        let now = Cell::new(1000);
        let (mut l, mut f) = (Lights::new(false), Fake::new(&now));
        f.slow = 400;
        for to in [0, BOTH, 0, UPPER, BOTH] {
            f.orders.clear();
            go(&mut l, &mut f, to, 2000);
            assert_eq!((f.lit, f.orders.len()), (to, 1));
        }
        // the hand is faster than the console
        for i in 0..200 {
            go(&mut l, &mut f, [BOTH, 0, UPPER][i % 3], 90);
        }
        go(&mut l, &mut f, BOTH, 5000);
        assert_eq!((f.lit, l.news()), (BOTH, None));
    }
    #[test]
    fn refused_or_failed_it_goes_on_quietly() {
        for failed in [false, true] {
            let now = Cell::new(1000);
            let (mut l, mut f) = (Lights::new(false), Fake::new(&now));
            go(&mut l, &mut f, 0, 60_000);
            f.orders.clear();
            (f.refuses, f.fails) = (!failed, failed);
            go(&mut l, &mut f, BOTH, 60_000);
            if failed {
                assert!(f.orders.is_empty() && l.tally.errors > 0);
            } else {
                assert!((50..80).contains(&(f.orders.len() as u32 + f.wholes)));
            }
            let news = l.news().unwrap();
            let word = if failed { "84 (fffffffb) after" } else { "04 (0), has refused 5 times (ffffffff) after" };
            assert!(news.contains(word) && news.len() < 120, "{news}");
            (f.refuses, f.fails) = (false, false);
            go(&mut l, &mut f, BOTH, 1100);
            assert_eq!(f.lit, BOTH);
            assert!(l.news().unwrap().starts_with("lights: 3 after 60"));
        }
    }
    #[test]
    fn without_a_reading_wake_is_repeated_once_but_never_confirmed() {
        let now = Cell::new(1000);
        let (mut l, mut f) = (Lights::new(false), Fake::new(&now));
        f.silent = true;
        go(&mut l, &mut f, BOTH, 5000);
        for to in [0, BOTH, UPPER, 0, BOTH] {
            f.orders.clear();
            go(&mut l, &mut f, to, 100_000);
            assert_eq!((f.lit, f.orders.len()), (to, if to == 0 { 1 } else { 2 }));
            assert!(l.unverified && !l.confirmed && l.tally.changes == 0);
        }
        // refused, it asks again
        f.refuses = true;
        go(&mut l, &mut f, 0, 2000);
        f.refuses = false;
        go(&mut l, &mut f, 0, 2000);
        assert_eq!(f.lit, 0);
    }
    #[test]
    fn one_light_for_both_screens() {
        let now = Cell::new(1000);
        let (mut l, mut f) = (Lights::new(true), Fake::new(&now));
        f.single = true;
        go(&mut l, &mut f, BOTH, 5000);
        for to in [0, BOTH, 0, BOTH] {
            f.orders.clear();
            go(&mut l, &mut f, to, 100_000);
            assert_eq!((f.lit, f.orders.len()), (to, 1), "{:?}", f.orders);
        }
        f.lit = 0;
        go(&mut l, &mut f, BOTH, 2500);
        assert_eq!((f.lit & LOWER, l.tally().fell), (LOWER, [1, 0]));
    }
    #[test]
    fn what_changes_by_itself_is_put_right() {
        let now = Cell::new(1000);
        let (mut l, mut f) = (Lights::new(false), Fake::new(&now));
        go(&mut l, &mut f, BOTH, 5000);
        f.lit = LOWER;
        go(&mut l, &mut f, BOTH, 2100);
        assert_eq!((f.lit, l.news().unwrap()), (BOTH, "lights: 3 was so, and the console says 06 (0)".into()));
        // under the lid the console lights them once more
        go(&mut l, &mut f, 0, 500);
        f.lit = BOTH;
        go(&mut l, &mut f, 0, 1100);
        assert_eq!((f.lit, l.tally().fell), (0, [1, 1]));
        // in the pocket it is left in peace: a look every half minute
        f.looks = 0;
        go(&mut l, &mut f, 0, 600_000);
        assert!(f.looks < 25, "{}", f.looks);
        for _ in 0..9 {
            f.lit = BOTH;
            go(&mut l, &mut f, 0, 31_000);
            assert_eq!(f.lit, 0);
        }
        assert_eq!(l.news().unwrap().matches("was so").count(), 3);
    }
    #[test]
    fn home_has_both_lit_whatever_was_known() {
        let now = Cell::new(1000);
        let pause = || now.set(now.get() + 5);
        let clock = || now.get();
        let (mut l, mut f) = (Lights::new(false), Fake::new(&now));
        // lit already: one look, no order
        go(&mut l, &mut f, BOTH, 100);
        let looks = f.looks;
        assert!(l.both(&mut f, clock, pause) == Outcome::Confirmed && f.orders.is_empty() && f.looks == looks + 1);
        // out of the dark
        go(&mut l, &mut f, 0, 60_000);
        let since = now.get();
        assert!(l.both(&mut f, clock, pause) == Outcome::Confirmed && f.lit == BOTH && now.get() - since < 60);
        // it believed them to be lit and they are not
        f.lit = 0;
        assert!(l.both(&mut f, clock, pause) == Outcome::Confirmed && f.lit == BOTH);
        // nobody carries it out: it does not keep HOME waiting for long
        f.lit = 0;
        f.fails = true;
        let since = now.get();
        assert!(l.both(&mut f, clock, pause) == Outcome::Failed && (500..520).contains(&(now.get() - since)));
        f.fails = false;
        // a console that says nothing has taken it down
        f.silent = true;
        assert_eq!(l.both(&mut f, clock, pause), Outcome::Unverified);
        f.refuses = true;
        assert_eq!(l.both(&mut f, clock, pause), Outcome::Failed);
        // back again everything is asked anew
        (f.silent, f.refuses, f.lit) = (false, false, LOWER);
        l.forget(now.get());
        go(&mut l, &mut f, BOTH, 200);
        assert_eq!(f.lit, BOTH);
    }
    #[test]
    fn home_waits_out_an_off_that_still_reports_both_lit() {
        let now = Cell::new(500);
        let (mut l, mut f) = (Lights::new(false), Fake::new(&now));
        l.turn(0, now.get(), &mut f);
        now.set(505);
        assert_eq!(l.both(&mut f, || now.get(), || now.set(now.get() + 5)), Outcome::Confirmed);
        assert_eq!((f.lit, f.orders.len()), (BOTH, 2));
        assert!(f.orders[1].0 >= 540 && now.get() >= 580 && f.due.is_empty());
        // A console which does not set BUSY immediately can return the old value just once.
        l.turn(0, now.get(), &mut f);
        now.set(now.get() + 5);
        f.report = Some((PANEL | BOTH, 0));
        l.turn(BOTH, now.get(), &mut f);
        assert!(!l.confirmed);
        assert_eq!(f.orders.last().unwrap().1, BOTH);
        f.report = None;
        go(&mut l, &mut f, BOTH, 100);
        assert!(l.confirmed && f.lit == BOTH);
    }
    #[test]
    fn one_missing_report_does_not_settle_a_lost_wake() {
        let now = Cell::new(1000);
        let (mut l, mut f) = (Lights::new(false), Fake::new(&now));
        go(&mut l, &mut f, 0, 100);
        f.deaf = 1;
        l.turn(BOTH, now.get(), &mut f);
        f.silent = true;
        go(&mut l, &mut f, BOTH, 32);
        assert!(!l.confirmed && f.lit == 0);
        f.silent = false;
        go(&mut l, &mut f, BOTH, 160);
        assert!(l.confirmed && f.lit == BOTH && l.tally.missing > 0);
    }
    #[test]
    fn stale_bits_on_a_powered_down_panel_or_on_error_do_not_count() {
        let now = Cell::new(1000);
        for (flags, rc) in [(3, 0), (7, -1), (0x87, 0), (0x87, -1), (0x0f, 0)] {
            let (mut l, mut f) = (Lights::new(false), Fake::new(&now));
            f.report = Some((flags, rc));
            let outcome = l.both(&mut f, || now.get(), || now.set(now.get() + 5));
            assert_ne!(outcome, Outcome::Confirmed, "{flags:#x}");
            if flags == 3 {
                assert!(f.wholes > 0);
            }
            if flags & (BUSY | FAILED) != 0 {
                assert!(f.orders.is_empty() && f.wholes == 0);
            }
            f.report = None;
            go(&mut l, &mut f, BOTH, 1000);
            assert!(l.confirmed, "{flags:#x}, result {rc}");
        }
    }
    #[test]
    fn an_upper_light_missing_at_start_is_not_a_2ds() {
        let now = Cell::new(1000);
        let (mut l, mut f) = (Lights::new(false), Fake::new(&now));
        f.lit = LOWER;
        go(&mut l, &mut f, BOTH, 200);
        assert_eq!((f.lit, f.orders.as_slice()), (BOTH, &[(1000, UPPER, 0)][..]));
        assert!(l.confirmed);
    }
    #[test]
    fn home_escalates_in_time_and_has_a_bound_even_with_a_stopped_clock() {
        let now = Cell::new(1000);
        let (mut l, mut f) = (Lights::new(false), Fake::new(&now));
        f.lit = 0;
        f.only_whole = true;
        assert_eq!(l.both(&mut f, || now.get(), || now.set(now.get() + 5)), Outcome::Confirmed);
        assert_eq!((f.wholes, f.lit), (1, BOTH));
        assert!(now.get() < 1500);
        f.fails = true;
        let pauses = Cell::new(0u32);
        assert_eq!(l.both(&mut f, || now.get(), || pauses.set(pauses.get() + 1)), Outcome::Failed);
        assert_eq!(pauses.get(), 100);
    }
    #[test]
    fn sleep_sends_once_without_waiting_and_forgets_on_wake() {
        let now = Cell::new(1000);
        let (mut l, mut f) = (Lights::new(false), Fake::new(&now));
        go(&mut l, &mut f, 0, 120);
        f.refuses = true;
        let looks = f.looks;
        l.sleep(now.get(), &mut f);
        assert_eq!((f.looks, l.tally.refused, f.lit), (looks, (1, -1), 0));
        f.refuses = false;
        l.forget(now.get());
        go(&mut l, &mut f, BOTH, 120);
        assert!(l.confirmed && f.lit == BOTH);
    }

    #[test]
    fn whatever_happens_it_comes_right() {
        let mut seed = 26u32;
        let mut dice = |n: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % n
        };
        for _ in 0..300 {
            let now = Cell::new(1000);
            let mut f = Fake::new(&now);
            f.single = dice(5) == 0;
            let mut l = Lights::new(f.single);
            f.silent = dice(5) == 0;
            for _ in 0..30 {
                f.slow = [1, 17, 40, 120, 700][dice(5) as usize];
                f.deaf = if f.silent { 0 } else { [0, 0, 1, 5][dice(4) as usize] };
                f.refuses = dice(4) == 0;
                if dice(6) == 0 && !f.silent {
                    f.lit = if f.single { [0, BOTH][dice(2) as usize] } else { dice(4) as u8 };
                }
                if dice(8) == 0 {
                    l.forget(now.get());
                }
                let to = if f.single { [0, BOTH][dice(2) as usize] } else { [0, UPPER, BOTH][dice(3) as usize] };
                go(&mut l, &mut f, to, [16, 90, 500, 4000][dice(4) as usize]);
            }
            (f.refuses, f.deaf) = (false, 0);
            go(&mut l, &mut f, BOTH, 6000);
            assert_eq!(f.lit, BOTH);
            go(&mut l, &mut f, 0, 6000);
            assert_eq!(f.lit, 0);
        }
    }
}
