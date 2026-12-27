// SPDX-License-Identifier: GPL-3.0-only
use super::{date, lists::Which, *};
use ft_base::{
    files::{Mem, Moody},
    Files, Mortal, Rng,
};
use ft_view::{
    demo::Demo,
    model::{Clock, Model},
    work::{Bench, Go, Work},
};
use std::{
    cell::Cell,
    format,
    string::String,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    sync::{Mutex, MutexGuard},
    vec,
};

const TODAY: Date = Date { year: 2026, month: 12, day: 25, hour: 21, min: 14, sec: 0 };
const TODO: &str = "/3ds/Fliptune/Drawer/Todo.txt";
const DAYS: &str = "/3ds/Fliptune/Drawer/Days.txt";

/// What waits for the card belongs to the console and not to a desk, and there is one console: every test has it for itself.
static CONSOLE: Mutex<()> = Mutex::new(());
std::thread_local! {
    static MINE: Cell<Option<MutexGuard<'static, ()>>> = const { Cell::new(None) };
}
/// A console with this desk open
struct Table {
    desk: Desk,
    demo: Demo,
    works: Vec<(Work, u64)>,
    now: u64,
    out: Vec<Intent>,
    may: (bool, bool),
}
impl Table {
    fn new(which: u8) -> Table {
        MINE.with(|m| m.set(Some(m.take().unwrap_or_else(|| CONSOLE.lock().unwrap_or_else(|e| e.into_inner())))));
        lists::forget();
        let mut demo = Demo::new();
        demo.status.date = TODAY;
        demo.status.language = 1;
        Table { desk: Desk::new(which), demo, works: vec![], now: 1000, out: vec![], may: (true, true) }
    }
    fn frame(&mut self, card: &dyn Files, i: Input) -> bool {
        self.now += 16;
        let i = Input { now: self.now, dt: 16, ..i };
        let mut out = vec![];
        let m = Moment { model: &self.demo, dt: 0.016, time: self.now as f64 / 1000.0, tilt: (0.0, 0.0), depth: 0.0 };
        let moves = self.desk.step(&m, &i, &mut out);
        self.demo.pass(16);
        self.obey(out);
        for (w, at) in core::mem::take(&mut self.works) {
            if at > self.now {
                self.works.push((w, at));
                continue;
            }
            match w.step(&Bench::new(card, self.may, TODAY, self.now as u32, false)) {
                Go::Wait(ms) => self.works.push((w, self.now + ms as u64)),
                Go::On => self.works.push((w, self.now)),
                Go::Over => {}
            }
        }
        moves
    }
    fn obey(&mut self, out: Vec<Intent>) {
        for o in out {
            match o {
                Intent::Work(w) => self.works.push((w, self.now)),
                Intent::Keep(page, what) => {
                    self.demo.kept.retain(|k| k.0 != page);
                    self.demo.kept.push((page, what));
                }
                o => {
                    self.demo.obey(&o);
                    self.out.push(o);
                }
            }
        }
    }
    /// The desk is left and opened again; what it wanted from the card goes on.
    fn again(&mut self, which: u8) {
        let mut out = vec![];
        self.desk.hand_in(&mut out);
        self.desk.leave(&mut out);
        self.obey(out);
        self.desk = Desk::new(which);
    }
    fn close(&mut self) {
        let mut out = vec![];
        self.desk.hand_in(&mut out);
        self.obey(out);
    }
    /// How long the desk takes to go after B
    fn leave(&mut self, card: &dyn Files) -> Option<u32> {
        self.frame(card, Input { keys: Keys::B, ..Input::default() });
        (0..200).find(|_| self.desk.back() || !self.frame_again(card)).filter(|_| self.desk.back()).map(|n| n * 16)
    }
    fn frame_again(&mut self, card: &dyn Files) -> bool {
        self.frame(card, Input::default());
        true
    }
    fn wait(&mut self, card: &dyn Files, ms: u32) {
        (0..ms.div_ceil(16)).for_each(|_| _ = self.frame(card, Input::default()));
    }
    fn press(&mut self, card: &dyn Files, k: Keys) {
        for _ in 0..3 {
            self.frame(card, Input { keys: k, ..Input::default() });
        }
        self.wait(card, 330);
    }
    fn tap(&mut self, card: &dyn Files, x: f32, y: f32) {
        for _ in 0..4 {
            self.frame(card, Input { touch: Some((x, y)), ..Input::default() });
        }
        self.wait(card, 330);
    }
    fn draw(&mut self, t: &mut Type) -> [usize; 2] {
        let m = Moment { model: &self.demo, dt: 0.016, time: 1.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut most = [0; 2];
        t.begin();
        for top in [true, false] {
            let mut l = List::default();
            l.clear(Rgba::BLACK);
            if top {
                self.desk.top(&m, &mut l, t);
            } else {
                self.desk.bottom(&m, &mut l, t);
            }
            most = [most[0].max(l.verts.len() / 3), most[1].max(l.cmds.len())];
        }
        most
    }
    fn texts(&self, w: Which) -> Vec<String> {
        self.desk.shared.lists.items(w).iter().map(|i| i.text.clone()).collect()
    }
}
fn letters() -> Type {
    crate::hands::letters(&crate::hands::FONTS)
}
fn read(card: &dyn Files, path: &str) -> String {
    String::from_utf8(card.read(path, 1 << 20).unwrap_or_default()).unwrap()
}

#[test]
fn a_line_is_written_ticked_and_kept() {
    let card = Mem::new();
    let mut t = Table::new(page::TODO);
    t.wait(&card, 200);
    t.tap(&card, 120.0, 45.0);
    assert!(t.desk.things[3].holds());
    // English letters, as the keys lie there
    t.tap(&card, 40.0, 180.0);
    for x in [60.0, 90.0, 120.0] {
        t.tap(&card, x, 80.0);
    }
    t.press(&card, Keys::B);
    assert!(!t.desk.things[3].holds() && !t.desk.back());
    assert_eq!(t.texts(Which::Todo).len(), 1);
    let text = t.texts(Which::Todo)[0].clone();
    assert_eq!(text.chars().count(), 3, "{text}");
    // a hand that trembles is still a tap
    let mut r = Rng::new(3);
    for _ in 0..8 {
        let at = (38.0 + r.range(-2.0, 2.0), 45.0 + r.range(-2.0, 2.0));
        t.frame(&card, Input { touch: Some(at), ..Input::default() });
    }
    t.wait(&card, 4000);
    assert_eq!(read(&card, TODO), format!("[x] {text}\n"));
    assert!(!t.desk.unsaved());
    assert!(t.desk.shared.lists.undo().is_some() && t.desk.shared.lists.undo().is_some());
    assert!(t.desk.shared.lists.undo().is_none() && t.texts(Which::Todo).is_empty());
}
/// Where one reads from the right the boxes, the tabs and the text begin there: they are touched where they are seen.
#[test]
fn a_list_from_the_right() {
    use ft_text::{tongue, words as file};
    use ft_view::{model::Setting, words};
    let card = Mem::new();
    card.put(TODO, "[ ] \u{5D0}\u{5D1}\n[ ] ab\n");
    let i = tongue::by_code("he").unwrap();
    words::keep(words::Words::load(&tongue::ALL[i], &file::file(&[])).unwrap());
    let mut t = Table::new(page::TODO);
    t.demo.settings[Setting::Language as usize] = i as i32 + 1;
    t.wait(&card, 300);
    // on the left lies no box any more, only the date
    t.tap(&card, 320.0 - 38.0, 45.0);
    t.wait(&card, 4000);
    assert_eq!(read(&card, TODO), "[x] \u{5D0}\u{5D1}\n[ ] ab\n");
    // the front tab is the right one
    t.tap(&card, 320.0 - 190.0, 16.0);
    t.wait(&card, 300);
    t.tap(&card, 320.0 - 80.0, 16.0);
    t.wait(&card, 300);
    t.tap(&card, 320.0 - 38.0, 45.0);
    t.wait(&card, 4000);
    assert_eq!(read(&card, TODO), "[ ] \u{5D0}\u{5D1}\n[ ] ab\n");
}
#[test]
fn what_is_begun_is_not_lost_when_the_console_closes() {
    let card = Mem::new();
    let mut t = Table::new(page::TODO);
    t.wait(&card, 200);
    t.press(&card, Keys::A);
    t.tap(&card, 60.0, 80.0);
    let mut out = vec![];
    t.desk.hand_in(&mut out);
    t.obey(out);
    t.wait(&card, 100);
    assert!(read(&card, TODO).starts_with("[ ] ") && t.desk.things[3].holds());
    // and it stays one
    t.tap(&card, 90.0, 80.0);
    t.press(&card, Keys::B);
    assert_eq!(t.texts(Which::Todo).len(), 1);
}
#[test]
fn a_day_from_the_calendar_and_back() {
    let card = Mem::new();
    card.put(TODO, "[ ] cake\n");
    let mut t = Table::new(page::TODO);
    t.wait(&card, 200);
    t.press(&card, Keys::DOWN);
    t.press(&card, Keys::Y);
    t.press(&card, Keys::DOWN);
    t.press(&card, Keys::A);
    t.wait(&card, 800);
    assert!(t.desk.shared.carried.is_some() && ORDER[t.desk.at] == page::CALENDAR);
    t.press(&card, Keys::RIGHT);
    t.press(&card, Keys::A);
    t.wait(&card, 800);
    assert_eq!(
        (ORDER[t.desk.at], t.desk.shared.lists.items(Which::Todo)[0].date),
        (page::TODO, Some(date::day(2026, 12, 26)))
    );
    // on the calendar it can be ticked, and a new one is written for that day
    t.desk.walk(2);
    t.wait(&card, 400);
    t.press(&card, Keys::DOWN);
    t.press(&card, Keys::A);
    assert!(t.desk.shared.lists.items(Which::Todo)[0].done);
    t.press(&card, Keys::DOWN);
    t.press(&card, Keys::A);
    t.wait(&card, 400);
    t.tap(&card, 60.0, 80.0);
    t.press(&card, Keys::B);
    t.wait(&card, 500);
    assert_eq!(
        (ORDER[t.desk.at], t.desk.shared.lists.items(Which::Todo)[1].date),
        (page::CALENDAR, Some(date::day(2026, 12, 26)))
    );
}
#[test]
fn the_timer_starts_waits_and_rings() {
    let card = Mem::new();
    let mut t = Table::new(page::TIMER);
    t.wait(&card, 100);
    t.press(&card, Keys::X);
    t.press(&card, Keys::X);
    for _ in 0..10 {
        t.press(&card, Keys::RIGHT);
    }
    t.press(&card, Keys::A);
    assert!(t.demo.wake(Clock::Timer).is_some_and(|w| (9_000..=10_000).contains(&w.at)));
    t.wait(&card, 2000);
    t.press(&card, Keys::A);
    let left = t.demo.wake(Clock::Timer);
    assert_eq!(left, None);
    t.wait(&card, 5000);
    t.press(&card, Keys::A);
    let at = t.demo.wake(Clock::Timer).unwrap().at;
    assert!((6_000..8_000).contains(&at), "{at}");
    t.wait(&card, 8000);
    assert_eq!(t.demo.ringing(), Some(Clock::Timer));
}
#[test]
fn the_alarm_is_set_by_its_winders() {
    let card = Mem::new();
    let mut t = Table::new(page::CLOCK);
    t.wait(&card, 100);
    // half a turn of the hours
    for a in 0..=30 {
        let a = a as f32 / 30.0 * (PI + 0.05);
        let at = (82.0 + 22.0 * libm::cosf(a), 108.0 + 22.0 * libm::sinf(a));
        t.frame(&card, Input { touch: Some(at), ..Input::default() });
    }
    t.wait(&card, 100);
    let w = t.demo.wake(Clock::Alarm).unwrap();
    assert!([12 * 60, 13 * 60].contains(&w.at), "{}", w.at);
    t.tap(&card, 79.0 + 27.0, 170.0);
    assert_eq!(t.demo.wake(Clock::Alarm).unwrap().days, 0b10);
    t.press(&card, Keys::X);
    assert_eq!(t.demo.wake(Clock::Alarm), None);
}
/// The week begins on another day in other countries: the calendar and the row of the alarm have their days there.
#[test]
fn the_week_begins_where_the_language_has_it() {
    use ft_text::{tongue, words as file};
    use ft_view::{model::Setting, words};
    let card = Mem::new();
    for (code, first) in [("ko", 20), ("de", 21), ("ar", 19)] {
        let i = tongue::by_code(code).unwrap();
        if code != "ko" {
            words::keep(words::Words::load(&tongue::ALL[i], &file::file(&[])).unwrap());
        }
        let mut t = Table::new(page::CALENDAR);
        t.demo.settings[Setting::Language as usize] = i as i32 + 1;
        t.wait(&card, 200);
        for column in [0, 6, 2] {
            // the first day is the one on the right in Arabic
            let from_left = if code == "ar" { 6 - column } else { column };
            t.tap(&card, 24.0 + 38.9 * (from_left as f32 + 0.5), 70.0);
            assert_eq!(t.desk.shared.day, date::day(2026, 12, first + column), "{code}, column {column}");
        }
        let mut t = Table::new(page::CLOCK);
        t.demo.settings[Setting::Language as usize] = i as i32 + 1;
        t.wait(&card, 200);
        t.press(&card, Keys::X);
        t.tap(&card, 79.0 + 27.0 * if code == "ar" { 5.0 } else { 1.0 }, 170.0);
        let second = date::day(2026, 12, first + 1).weekday();
        assert_eq!(t.demo.wake(Clock::Alarm).unwrap().days, 1 << second, "{code}");
    }
}
/// The music has the card for a long time, and three changes come one after the other: the last one is what lies there.
#[test]
fn the_newest_list_is_the_one_that_stays() {
    let card = Mem::new();
    card.put(TODO, "[ ] a\n[ ] b\n[ ] c\n");
    let mut t = Table::new(page::TODO);
    t.wait(&card, 200);
    t.may.1 = false;
    for i in 0..3 {
        t.tap(&card, 38.0, 45.0 + 23.0 * i as f32);
        t.wait(&card, 4000);
    }
    assert!(t.desk.unsaved() && read(&card, TODO).starts_with("[ ] a"));
    t.may.1 = true;
    // whichever job is asked first
    t.works.reverse();
    t.wait(&card, 300);
    assert_eq!(read(&card, TODO), "[x] a\n[x] b\n[x] c\n");
    assert!(!t.desk.unsaved() && t.works.is_empty());
}
/// The desk is left while the card is busy, and somebody comes back before it has been written.
#[test]
fn a_desk_goes_on_where_the_one_before_it_was_left() {
    let card = Mem::new();
    card.put(TODO, "[ ] a\n[ ] b\n");
    let mut t = Table::new(page::TODO);
    t.wait(&card, 200);
    t.tap(&card, 38.0, 45.0);
    // a good card does not let anybody wait
    t.press(&card, Keys::B);
    assert!(t.leave(&card).is_some_and(|ms| ms <= 100));
    t.again(page::TODO);
    t.wait(&card, 100);
    t.may.1 = false;
    t.tap(&card, 38.0, 45.0 + 23.0);
    t.press(&card, Keys::B);
    let ms = t.leave(&card).unwrap();
    assert!((1000..1600).contains(&ms), "{ms}");
    t.again(page::TODO);
    t.wait(&card, 400);
    let done = |t: &Table| t.desk.shared.lists.items(Which::Todo).iter().map(|i| i.done).collect::<Vec<_>>();
    assert_eq!(done(&t), [true, true]);
    // and what is changed now stands beside what was changed then
    t.tap(&card, 38.0, 45.0);
    t.may.1 = true;
    t.wait(&card, 4000);
    assert_eq!(read(&card, TODO), "[ ] a\n[x] b\n");
}
/// The card is full, or not there: the desk says so once, and goes on trying when it is gone.
#[test]
fn a_card_that_does_not_take_it() {
    let full = AtomicBool::new(true);
    let card = Moody { card: Mem::new(), fails: |call: &str, _: &str| call == "write" && full.load(Relaxed) };
    let mut t = Table::new(page::TODO);
    t.wait(&card, 200);
    t.press(&card, Keys::A);
    t.tap(&card, 60.0, 80.0);
    t.press(&card, Keys::A);
    t.press(&card, Keys::B);
    // also from the other end of the desk one comes to where it stands
    t.desk.walk(4);
    t.wait(&card, 100);
    assert_eq!(t.leave(&card), None);
    t.wait(&card, 400);
    assert_eq!((ORDER[t.desk.at], t.desk.shared.lists.failed(Which::Todo).is_some()), (page::TODO, true));
    let ms = t.leave(&card).unwrap();
    assert!(ms <= 200, "{ms}");
    t.again(page::CALENDAR);
    t.wait(&card, 200);
    assert_eq!(t.texts(Which::Todo).len(), 1);
    assert!(t.desk.shared.lists.failed(Which::Todo).is_some());
    full.store(false, Relaxed);
    t.wait(&card, 5200);
    assert!(read(&card.card, TODO).starts_with("[ ] ") && !t.desk.unsaved());
    assert_eq!(t.desk.shared.lists.failed(Which::Todo), None);
}
#[test]
fn a_lost_list_save_keeps_the_latest_text() {
    let card = Mem::new();
    let mut t = Table::new(page::TODO);
    t.wait(&card, 200);
    t.desk.shared.lists.add("[ ] remember\n").unwrap();
    t.close();
    assert!(!t.works.is_empty());
    t.works.clear();
    t.wait(&card, 200);
    assert!(read(&card, TODO).contains("remember"));
    assert!(!t.desk.unsaved());
}
/// Where there is no room, nobody is asked to write.
#[test]
fn a_list_that_is_full_or_cannot_be_read() {
    let card = Mem::new();
    card.put(TODO, (0..200).map(|i| format!("[ ] 2026-12-25 {i}\n")).collect::<String>());
    card.put(DAYS, (0..20).map(|i| format!("12-{:02} {i}\n", i + 1)).collect::<String>());
    let mut t = Table::new(page::CALENDAR);
    t.wait(&card, 200);
    t.press(&card, Keys::A);
    t.wait(&card, 400);
    assert_eq!(ORDER[t.desk.at], page::CALENDAR);
    t.desk.walk(3);
    t.wait(&card, 400);
    t.press(&card, Keys::A);
    assert!(!t.desk.things[3].holds());
    // one that is there can be written on
    (0..210).for_each(|_| t.press(&card, Keys::DOWN));
    t.press(&card, Keys::Y);
    t.press(&card, Keys::A);
    assert!(t.desk.things[3].holds());
    t.tap(&card, 60.0, 80.0);
    t.press(&card, Keys::B);
    assert!(t.texts(Which::Todo)[199].len() > 3 && t.texts(Which::Todo).len() == 200);
    // all days are there, however many somebody has written on a PC, and one more
    t.press(&card, Keys::X);
    (0..30).for_each(|_| t.press(&card, Keys::DOWN));
    t.press(&card, Keys::A);
    assert!(t.desk.things[3].holds());
    // and without a card there is nothing to write on
    let gone = Moody { card: Mem::new(), fails: |_: &str, _: &str| true };
    let mut t = Table::new(page::TODO);
    t.wait(&gone, 300);
    t.press(&gone, Keys::A);
    t.tap(&gone, 120.0, 45.0);
    assert!(!t.desk.things[3].holds() && t.desk.shared.lists.failed(Which::Todo).is_some());
    let mut t = Table::new(page::CALENDAR);
    t.wait(&gone, 300);
    (0..5).for_each(|_| t.press(&gone, Keys::DOWN));
    t.press(&gone, Keys::A);
    assert_eq!(t.leave(&gone), None);
    assert_eq!(t.leave(&gone), Some(0));
}
/// A slip in the hand: it is kept when the console closes, and nobody walks away with it.
#[test]
fn a_slip_in_the_hand() {
    for days in [false, true] {
        let card = Mem::new();
        let file = [TODO, DAYS][days as usize];
        let mut t = Table::new(page::TODO);
        t.wait(&card, 200);
        if days {
            t.press(&card, Keys::X);
        }
        t.press(&card, Keys::A);
        t.tap(&card, 60.0, 80.0);
        t.tap(&card, 90.0, 215.0);
        t.wait(&card, 400);
        assert!(t.desk.shared.carried.is_some());
        t.press(&card, Keys::RIGHT);
        t.close();
        t.wait(&card, 100);
        let line = read(&card, file);
        assert!(line.starts_with(["[ ] ", "12-26 "][days as usize]), "{line}");
        // whichever way: along the desk, B, or the way back in the bar
        for way in 0..4 {
            match way {
                0 => (0..9).for_each(|_| _ = t.frame(&card, Input { pad: (-1.0, 0.0), ..Input::default() })),
                1 => t.tap(&card, 316.0, 100.0),
                2 => t.press(&card, Keys::B),
                _ => t.tap(&card, 40.0, 222.0),
            }
            t.wait(&card, 400);
            assert!(t.desk.things[3].holds() && !t.desk.back() && ORDER[t.desk.at] == page::TODO, "{way}");
            t.tap(&card, 90.0, 215.0);
            t.wait(&card, 400);
            assert!(t.desk.shared.carried.is_some(), "{way}");
        }
        t.press(&card, Keys::A);
        t.wait(&card, 4400);
        let line = read(&card, file);
        assert!(line.starts_with(["[ ] 2026-12-26 ", "12-26 "][days as usize]) && line.lines().count() == 1, "{line}");
        assert_eq!(ORDER[t.desk.at], page::TODO);
    }
}
/// A line that somebody has written on a computer, longer than one can write here: opened, ticked and moved it stays whole.
#[test]
fn a_line_longer_than_ours() {
    let card = Mem::new();
    let long = "가나다라 마바사 ".repeat(60);
    let long = long.trim();
    card.put(TODO, format!("{long}\n"));
    let mut t = Table::new(page::TODO);
    t.wait(&card, 300);
    t.tap(&card, 120.0, 44.0);
    assert!(t.desk.things[t.desk.at].holds());
    t.press(&card, Keys::B);
    t.wait(&card, 100);
    t.press(&card, Keys::A);
    t.wait(&card, 4000);
    assert!(t.desk.shared.lists.items(Which::Todo)[0].done);
    assert_eq!(read(&card, TODO), format!("[x] {long}\n"));
}
/// What was read from the signs of another console goes onto the list, also when the desk had to be made anew for it.
#[test]
fn a_list_from_another_console() {
    let card = Mem::new();
    let mut t = Table::new(page::CALENDAR);
    t.desk.given(Given::Text("12/24 도서관 책 반납\n\n자전거 바퀴 바람 넣기\n".into()));
    t.wait(&card, 600);
    assert_eq!(t.texts(Which::Todo), ["도서관 책 반납", "자전거 바퀴 바람 넣기"]);
    assert_eq!(ORDER[t.desk.at], page::TODO);
    t.wait(&card, 4000);
    assert_eq!(t.desk.shared.lists.items(Which::Todo)[0].date.map(|d| (d.month, d.day)), Some((12, 24)));
    assert_eq!(read(&card, TODO).matches("도서관 책 반납").count(), 1);
    // one step, and never more than fit
    t.desk.given(Given::Text("건전지\n".repeat(400)));
    t.wait(&card, 600);
    assert_eq!(t.texts(Which::Todo).len(), 200);
    t.desk.shared.lists.undo();
    assert_eq!(t.texts(Which::Todo).len(), 2);
}
#[test]
fn only_a_date() {
    let card = Mem::new();
    let mut t = Table::new(page::CALENDAR);
    t.wait(&card, 200);
    t.press(&card, Keys::A);
    t.wait(&card, 400);
    // a key that is held long gives the sign that is printed small on it: 1 2 / 2 8
    t.tap(&card, 40.0, 180.0);
    for (x, y) in [(25.0, 77.0), (55.0, 77.0), (67.0, 112.0), (55.0, 77.0), (237.0, 77.0)] {
        (0..50).for_each(|_| _ = t.frame(&card, Input { touch: Some((x, y)), ..Input::default() }));
        t.wait(&card, 100);
    }
    // the slip has its date, and the words are still to come
    t.press(&card, Keys::B);
    assert!(t.desk.things[3].holds() && t.texts(Which::Todo).is_empty());
    t.tap(&card, 60.0, 80.0);
    t.press(&card, Keys::B);
    t.wait(&card, 400);
    assert_eq!(t.desk.shared.lists.items(Which::Todo)[0].date, Some(date::day(2026, 12, 28)));
    assert_eq!((t.texts(Which::Todo)[0].len(), ORDER[t.desk.at]), (1, page::CALENDAR));
}
#[test]
fn one_edge_tap_moves_one_place_along_the_desk() {
    let card = Mem::new();
    let mut t = Table::new(page::CALCULATOR);
    t.wait(&card, 200);
    for &which in ORDER.iter().skip(1) {
        t.tap(&card, 312.0, 95.0);
        assert_eq!(ORDER[t.desk.at], which);
    }
    for &which in ORDER.iter().rev().skip(1) {
        for _ in 0..30 {
            t.frame(&card, Input { touch: Some((8.0, 95.0)), ..Input::default() });
        }
        t.wait(&card, 330);
        assert_eq!(ORDER[t.desk.at], which);
    }
}
/// Whoever presses with a hand that trembles presses, and nothing else happens.
#[test]
fn a_hand_that_trembles() {
    let card = Mem::new();
    let mut r = Rng::new(9);
    let mut shaky = |t: &mut Table, (x, y): (f32, f32)| {
        for _ in 0..9 {
            let at = (x + r.range(-2.4, 2.4), y + r.range(-2.4, 2.4));
            t.frame(&card, Input { touch: Some(at), ..Input::default() });
        }
        t.wait(&card, 200);
    };
    let mut t = Table::new(page::TIMER);
    t.wait(&card, 100);
    t.tap(&card, 40.0, 20.0);
    t.wait(&card, 20_000);
    // beside the grip nothing happens to one that runs
    shaky(&mut t, (160.0, 180.0));
    let left = t.demo.wake(Clock::Timer).unwrap().at;
    assert!((155_000..160_000).contains(&left), "{left}");
    // on it, it stops where it was
    shaky(&mut t, (185.0, 95.0));
    assert_eq!(t.demo.wake(Clock::Timer), None);
    t.wait(&card, 1500);
    shaky(&mut t, (185.0, 95.0));
    let on = t.demo.wake(Clock::Timer).unwrap().at;
    assert!((left - 3000..left).contains(&on), "{on} of {left}");
    // as long as the hand turns the dial the old time goes on, and the new one counts when it lets go
    for a in 0..10 {
        let a = a as f32 * 0.08;
        let at = (160.0 + 70.0 * libm::cosf(a), 102.0 + 70.0 * libm::sinf(a));
        t.frame(&card, Input { touch: Some(at), ..Input::default() });
    }
    assert!(t.demo.wake(Clock::Timer).unwrap().at < on);
    t.wait(&card, 100);
    let now = t.demo.wake(Clock::Timer).unwrap().at;
    assert!((7 * 60_000..10 * 60_000).contains(&now), "{now}");
    let mut t = Table::new(page::CLOCK);
    t.wait(&card, 100);
    shaky(&mut t, (82.0, 108.0));
    shaky(&mut t, (238.0, 108.0));
    assert_eq!(t.demo.wake(Clock::Alarm), None);
}
#[test]
fn midnight() {
    let card = Mem::new();
    let mut t = Table::new(page::CALENDAR);
    t.wait(&card, 100);
    t.demo.status.date = Date { day: 26, hour: 0, min: 0, ..TODAY };
    t.wait(&card, 100);
    assert_eq!(t.desk.shared.day, date::day(2026, 12, 26));
    // another day that somebody looks at stays
    t.press(&card, Keys::RIGHT);
    t.demo.status.date = Date { day: 27, hour: 0, min: 0, ..TODAY };
    t.wait(&card, 100);
    t.press(&card, Keys::RIGHT);
    t.demo.status.date = Date { day: 29, hour: 0, min: 0, ..TODAY };
    t.wait(&card, 100);
    assert_eq!(t.desk.shared.day, date::day(2026, 12, 28));
}
/// The stopwatch goes on while the console sleeps, while the desk is closed, and while the app is not there.
#[test]
fn the_stopwatch_goes_on() {
    let card = Mem::new();
    let mut t = Table::new(page::STOPWATCH);
    let later = |t: &mut Table, s: i64| t.demo.status.date = Date::from_seconds(t.demo.status.date.seconds() + s);
    let mut all = letters();
    t.wait(&card, 100);
    t.press(&card, Keys::A);
    let shown = |t: &Table| {
        let kept = t.demo.kept.iter().find(|k| k.0 == page::STOPWATCH).unwrap().1.clone();
        u64::from_le_bytes(kept[2..10].try_into().unwrap())
    };
    // ten seconds awake, an hour of sleep, in which only the clock of the console goes on
    t.wait(&card, 10_000);
    later(&mut t, 3600);
    t.wait(&card, 64);
    t.draw(&mut all);
    t.press(&card, Keys::A);
    let ms = shown(&t);
    assert!((3_609_000..3_612_000).contains(&ms), "{ms}");
    t.press(&card, Keys::A);
    // closed for a minute
    t.again(page::STOPWATCH);
    t.now += 60_000;
    later(&mut t, 60);
    t.wait(&card, 100);
    // and the app began anew an hour later, its own time at nothing
    let kept = t.demo.kept.clone();
    let date = t.demo.status.date;
    let mut t = Table::new(page::STOPWATCH);
    (t.demo.kept, t.demo.status.date, t.now) = (kept, date, 10);
    later(&mut t, 3600);
    t.wait(&card, 100);
    t.press(&card, Keys::A);
    let ms = shown(&t);
    assert!((7_268_000..7_275_000).contains(&ms), "{ms}");
}
/// The power goes at every single byte: afterwards the list is the old one or the new one.
#[test]
fn cuts() {
    let old = "[ ] one\n[ ] two\n";
    for cut in 1.. {
        let card = Mem::new();
        card.put(TODO, old);
        let card = Mortal::new(card, cut);
        let mut t = Table::new(page::TODO);
        t.wait(&card, 100);
        t.tap(&card, 38.0, 45.0);
        t.wait(&card, 4000);
        let dead = card.dead();
        let there = read(&card.card, TODO);
        assert!(dead || !t.desk.unsaved());
        assert!(t.desk.unsaved() || there == "[x] one\n[ ] two\n", "{cut}");
        assert!(!dead || !there.is_empty() || card.card.read(TODO, 100).is_err(), "{cut}");
        // the console is switched on again
        let mut t = Table::new(page::TODO);
        t.wait(&card.card, 200);
        assert!([["one", "two"]].iter().any(|n| t.texts(Which::Todo) == n), "{cut}: {there:?}");
        if !dead {
            assert_eq!(there, "[x] one\n[ ] two\n");
            break;
        }
    }
}
/// Two thousand things made in one month: they are there, and the picture stays as light as with one.
#[test]
fn a_month_that_is_full() {
    let card = Mem::new();
    for i in 0..2000 {
        let (d, h, m) = (i % 31 + 1, i / 31 / 60, i / 31 % 60);
        card.put(&format!("/3ds/Fliptune/Drawer/2026-12/12{d:02}-{h:02}{m:02}.txt"), "a");
    }
    let (mut all, mut t) = (letters(), Table::new(page::CALENDAR));
    t.wait(&card, 1000);
    let there = t.desk.shared.lists.notes(2026, 12).map(|n| n.map(|n| n.len()));
    assert_eq!(there, Some(Ok(2000)));
    t.press(&card, Keys::UP);
    (0..70).for_each(|_| t.press(&card, Keys::DOWN));
    let [triangles, orders] = t.draw(&mut all);
    assert!(triangles < 2000 && orders <= 60, "{triangles} {orders}");
    // one that was made is opened
    t.press(&card, Keys::UP);
    t.press(&card, Keys::A);
    assert!(matches!(t.desk.wants(), Some(Want::Page(page::NOTE, Given::File(p))) if p.contains("/1225-")));
}
#[test]
fn anything_at_all() {
    let long = "가나다라 마바사 ".repeat(11);
    let mut lines: String = (0..198).map(|i| format!("[ ] 2026-12-{:02} {i} {long}\n", i % 31 + 1)).collect();
    lines += "[ ] a\n";
    let mut all = letters();
    let mut most = [0; 2];
    for seed in 0..8 {
        let away = AtomicBool::new(false);
        let card = Moody { card: Mem::new(), fails: |_: &str, _: &str| away.load(Relaxed) };
        if seed % 2 == 0 {
            card.card.put(TODO, lines.clone());
            card.card.put(DAYS, (0..8).map(|i| format!("0{}-0{} {long}\n", i + 1, i + 1)).collect::<String>());
        }
        let mut r = Rng::new(77 + seed);
        let mut t = Table::new(ORDER[seed as usize % 6]);
        // both languages, large letters, the left hand
        t.demo.status.language = if seed & 2 == 0 { 1 } else { 2 };
        t.demo.settings[Setting::Letters as usize] = (seed >= 3) as i32;
        t.demo.settings[Setting::LeftHand as usize] = (seed % 3 == 0) as i32;
        if seed % 2 == 0 {
            t.wait(&card, 100);
            assert_eq!(t.texts(Which::Todo).len(), 199);
        }
        for n in 0..1700 {
            // meanwhile the music goes on, and somebody takes the card out and puts it back
            if r.below(40) == 0 {
                t.demo.obey(&[Intent::Next, Intent::Toggle][r.below(2) as usize]);
            }
            if n > 0 && r.below(if away.load(Relaxed) { 20 } else { 90 }) == 0 {
                away.fetch_xor(true, Relaxed);
            }
            let i = match r.below(8) {
                0 | 1 => Input { keys: Keys(1 << r.below(12)), ..Input::default() },
                2 => Input { pad: (r.range(-1.0, 1.0), 0.0), ..Input::default() },
                _ => {
                    let at = (r.range(0.0, 320.0), r.range(0.0, 240.0));
                    Input { touch: Some(at), ..Input::default() }
                }
            };
            for _ in 0..1 + r.below(6) {
                let touch = i.touch.map(|(x, y)| (x + r.range(-9.0, 9.0), y + r.range(-9.0, 9.0)));
                t.frame(&card, Input { touch, ..i });
            }
            for _ in 0..r.below(20) {
                t.frame(&card, Input::default());
            }
            t.desk.shared.lists.stay();
            t.may = (r.below(20) > 0, r.below(5) > 0);
            if n % 5 == 0 {
                let now = t.draw(&mut all);
                most = [most[0].max(now[0]), most[1].max(now[1])];
            }
        }
        t.may = (true, true);
        away.store(false, Relaxed);
        while t.desk.shared.lists.undo().is_some() {}
        if seed % 2 == 0 {
            t.wait(&card, 8000);
            assert_eq!(read(&card, TODO), lines, "seed {seed}");
        }
    }
    std::println!("at most {} triangles, {} orders", most[0], most[1]);
    // the most orders come while one thing slides away and its neighbour comes: both are drawn, with letters from two pages
    assert!(most[0] <= 6000 && most[1] <= 100, "{most:?}");
}
