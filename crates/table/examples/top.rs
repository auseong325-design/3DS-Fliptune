// SPDX-License-Identifier: GPL-3.0-only
//! The long desk with calendar, things to do, timer, stopwatch, calculator and clock, in shots/top/:
//!     cargo run --release -p ft-table --example top [ko|en|ko-large-left|en-large] [name]
mod common;
use ft_base::files::Mem;
use ft_table::page;
use ft_view::{
    model::{Clock, Wake},
    Intent, Keys,
};

const TODO: [&str; 2] = [
    "[ ] 2026-12-28 치과 3시\n[ ] 2026-12-24 도서관 책 반납\n[x] 우표 사기\n[ ] 자전거 바퀴 바람 넣기\n[ ] 2026-12-31 연하장 부치기\n\
     [ ] 화분에 물 주기\n[ ] 2027-01-04 새 학기 시간표 뽑아서 냉장고에 붙이고 한 장은 가방에 넣어 두기\n[ ] 건전지\n[ ] 창문 틈 막기\n",
    "[ ] 2026-12-28 Dentist at 3\n[ ] 2026-12-24 Bring back library books\n[x] Buy stamps\n[ ] Pump up the bicycle\n\
     [ ] 2026-12-31 Post the new year cards\n[ ] Water the plants\n[ ] 2027-01-04 Print the new timetable, one for the fridge and one for the bag\n\
     [ ] Batteries\n[ ] Seal the window\n",
];
const DAYS: [&str; 2] = [
    "2026-12-28 겨울 여행\n01-03 할머니 생신\n2026-09-17 고양이 온 날\n",
    "2026-12-28 Winter trip\n01-03 Grandma's birthday\n2026-09-17 The cat came\n",
];
const TODO_AT: &str = "/3ds/Fliptune/Drawer/Todo.txt";
const DAYS_AT: &str = "/3ds/Fliptune/Drawer/Days.txt";
fn card(korean: bool) -> Mem {
    let m = common::two_years();
    m.put(TODO_AT, TODO[!korean as usize]);
    m.put(DAYS_AT, DAYS[!korean as usize]);
    m
}

fn main() {
    let korean = !std::env::args().nth(1).is_some_and(|a| a.starts_with("en"));
    common::looks_with(
        "top",
        || card(korean),
        |_, open| {
            let new = |n| open(ft_table::page(n).unwrap());
            let mut d = new(page::CALENDAR);
            d.wait(900);
            d.shot("month");
            d.press(Keys::RIGHT);
            d.press(Keys::RIGHT);
            d.press(Keys::RIGHT);
            d.wait(300);
            d.press(Keys::DOWN);
            d.wait(400);
            d.shot("day");
            d.hold(270.0, 18.0, 60);
            d.strip("page", 8, 56);
            d.wait(400);
            d.press(Keys::Y);
            d.wait(400);
            d.shot("choices");
            d.press(Keys::B);
            d.wait(300);
            d.press(Keys::A);
            d.wait(500);
            for (x, y) in [(60.0, 80.0), (90.0, 110.0), (120.0, 80.0), (200.0, 110.0), (30.0, 80.0)] {
                d.tap(x, y);
            }
            d.shot("writes");

            let mut d = new(page::TODO);
            d.wait(500);
            d.shot("todo");
            d.tap(40.0, 45.0);
            d.strip("falls", 8, 56);
            d.wait(400);
            d.press(Keys::X);
            d.wait(400);
            d.shot("days");
            d.press(Keys::X);
            d.press(Keys::Y);
            d.wait(400);
            (0..3).for_each(|_| d.press(Keys::DOWN));
            d.press(Keys::A);
            d.wait(500);
            d.shot("signs");

            let mut d = new(page::TIMER);
            d.wait(200);
            d.shot("timer");
            d.tap(48.0, 184.0);
            d.wait(62_000);
            d.shot("runs");
            d.stroke(&[(160.0, 40.0), (222.0, 102.0), (160.0, 164.0), (98.0, 102.0)], 700);
            d.wait(300);
            d.shot("turned");

            let mut d = new(page::STOPWATCH);
            d.wait(200);
            d.press(Keys::A);
            for ms in [12_340, 9_870, 11_020, 75_000] {
                d.wait(ms);
                d.press(Keys::X);
            }
            d.wait(300);
            d.shot("laps");
            d.hold(224.0, 84.0, 90);
            d.shot("pushed");

            let mut d = new(page::CALCULATOR);
            d.wait(200);
            // 1280 x 12 + 15 %
            for (col, row) in
                [(1, 2), (2, 2), (2, 0), (1, 3), (4, 1), (1, 2), (2, 2), (5, 3), (4, 3), (1, 2), (2, 1), (5, 2)]
            {
                d.tap(52.0 + col as f32 * 43.0, 32.0 + row as f32 * 46.0);
            }
            d.wait(300);
            d.shot("sums");
            d.hold(52.0 + 4.0 * 43.0, 32.0 + 3.0 * 46.0, 60);
            d.shot("key");

            let mut d = new(page::CLOCK);
            d.wait(200);
            d.shot("clock");
            d.press(Keys::X);
            d.press(Keys::Y);
            (0..4).for_each(|_| d.press(Keys::DOWN));
            d.press(Keys::A);
            d.wait(700);
            d.shot("alarm");
            d.press(Keys::B);
            d.pad = (-1.0, 0.0);
            d.strip("walk", 8, 40);

            // the seldom ones: nothing yet, far too much, a slip on its way to its day, both bells
            let mut d = new(page::TODO);
            d.card.put(TODO_AT, "");
            d.card.put(DAYS_AT, "");
            d.page = ft_table::page(page::TODO).unwrap();
            d.wait(500);
            d.shot("empty");
            let long = if korean {
                "아주 긴 할 일 하나를 끝까지 적어 두고 "
            } else {
                "a thing to do that is far too long "
            };
            let mut d = new(page::TODO);
            let row = |i| format!("[ ] 2026-12-{:02} {i} {}\n", i % 31 + 1, long.repeat(5));
            d.card.put(TODO_AT, (0..200).map(row).collect::<String>());
            d.card.put(DAYS_AT, (1..9).map(|i| format!("0{i}-0{i} {}\n", long.repeat(4))).collect::<String>());
            d.page = ft_table::page(page::TODO).unwrap();
            d.wait(900);
            d.press(Keys::DOWN);
            d.wait(300);
            d.shot("full");
            d.press(Keys::Y);
            d.wait(300);
            d.shot("more");
            d.press(Keys::DOWN);
            d.press(Keys::A);
            d.wait(900);
            d.shot("carried");
            d.press(Keys::B);
            d.wait(700);
            d.shot("long");
            let mut d = new(page::TIMER);
            d.wait(100);
            d.press(Keys::X);
            d.press(Keys::X);
            d.press(Keys::RIGHT);
            d.press(Keys::A);
            d.wait(5600);
            d.shot("rings");
            let mut d = new(page::CLOCK);
            d.wait(100);
            d.stroke(&[(104.0, 108.0), (82.0, 130.0), (60.0, 108.0), (82.0, 86.0), (100.0, 95.0)], 600);
            d.wait(300);
            d.press(Keys::RIGHT);
            d.press(Keys::RIGHT);
            d.press(Keys::UP);
            d.wait(400);
            d.shot("wound");
            let mut d = new(page::STOPWATCH);
            d.wait(200);
            d.press(Keys::A);
            for ms in 0..16 {
                d.wait(700 + ms * 90);
                d.press(Keys::X);
            }
            d.wait(400);
            d.press(Keys::Y);
            d.wait(300);
            d.shot("many");
            let mut d = new(page::CALCULATOR);
            d.wait(200);
            for (col, row) in [(1, 2), (4, 0), (1, 3), (5, 3)] {
                d.tap(52.0 + col as f32 * 43.0, 32.0 + row as f32 * 46.0);
            }
            d.press(Keys::Y);
            d.press(Keys::DOWN);
            d.press(Keys::A);
            d.strip("torn", 8, 48);
            d.wait(400);
            d.shot("wrong");

            // what a month looks like in which something was made on every day, and a slip that waits for its day there
            let mut d = new(page::CALENDAR);
            for day in 1..=31 {
                for (hour, ext) in [(9, "txt"), (10, "png"), (11, "wav")] {
                    d.card.put(&format!("/3ds/Fliptune/Drawer/2026-12/12{day:02}-{hour:02}00.{ext}"), "a");
                }
            }
            d.card.put(DAYS_AT, (1..=31).map(|i| format!("12-{i:02} {i}\n")).collect::<String>());
            d.page = ft_table::page(page::CALENDAR).unwrap();
            d.wait(900);
            d.shot("signed");
            let mut d = new(page::TODO);
            d.wait(400);
            d.press(Keys::X);
            d.press(Keys::A);
            d.wait(300);
            for (x, y) in [(60.0, 80.0), (90.0, 110.0), (120.0, 80.0), (90.0, 215.0)] {
                d.tap(x, y);
            }
            d.wait(500);
            d.shot("which");
            // nobody has a card in the console, then one that is full, and then one with room again
            let mut d = new(page::CALENDAR);
            d.refuses = |_| true;
            d.page = ft_table::page(page::CALENDAR).unwrap();
            d.wait(500);
            d.shot("gone");
            d.pad = (1.0, 0.0);
            d.wait(400);
            d.shot("lost");
            let mut d = new(page::TODO);
            d.wait(500);
            d.refuses = |c| c == "write";
            d.tap(40.0, 45.0 + 23.0);
            d.wait(3400);
            d.shot("refused");
            d.pad = (-1.0, 0.0);
            d.wait(500);
            d.shot("said");
            d.refuses = |_| false;
            d.wait(6000);
            // the alarm rings, and somebody sleeps a little longer
            let mut d = new(page::CLOCK);
            d.wait(100);
            d.press(Keys::X);
            d.demo.ringing = Some(Clock::Alarm);
            d.wait(300);
            d.shot("wakes");
            d.demo.ringing = None;
            d.demo.obey(&Intent::Wake(Clock::Alarm, Some(Wake { at: 21 * 60 + 18, song: false, days: 0 })));
            d.wait(1200);
            d.shot("nap");
        },
    );
}
