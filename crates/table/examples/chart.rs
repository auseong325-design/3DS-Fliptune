// SPDX-License-Identifier: GPL-3.0-only
//! The songs of the month in all their states, in shots/chart/:
//!     cargo run --release -p ft-table --example chart [ko|en|ko-large-left|en-large] [name]
mod common;
use common::{looks_with, two_years};
use ft_base::{Date, Mem};
use ft_drawer::heard::{heard, Heard};
use ft_table::page;
use ft_view::{demo::Demo, Keys, Model};

/// What somebody has heard in five months, more often what stands first
fn card() -> Mem {
    let (card, d) = (two_years(), Demo::new());
    for (n, month) in [8u8, 9, 10, 11, 12].into_iter().enumerate() {
        for k in 0..if n == 0 { 2 } else { 14u32 } {
            let id = (k * 7 + n as u32 * 11) % 60;
            let (i, path) = (d.info(id), d.file_of(id).0);
            for t in 0..(31 - 2 * k).max(1) {
                let when =
                    Date { year: 2026, month, day: 1 + (t * (k + 1) % 24) as u8, hour: 20, min: t as u8, sec: 0 };
                heard(&card, &Heard::new(&path, i.title, i.artist, i.ms / 1000, 0, when), when).unwrap();
            }
        }
    }
    // a month with everything in it: many songs, some of them with names of all sorts, and more things than there is room for
    let odd = [
        ("아주 긴 제목을 가진 노래인데 어디서 끝날지 아무도 모른다 (2003 리마스터)", "여러 사람과 그 친구들"),
        ("שיר של לילה", "מישהו"),
        ("أغنية الصباح", "شخص ما"),
        ("夜のうた", "だれか"),
        ("A Very Long Title of a Song That Goes On and On Without an End", "Somebody and the Others"),
    ];
    for k in 0..120u32 {
        let (id, days) = (k % 60, 1 + (121 - k) / 5);
        let (i, path) = (d.info(id), d.file_of(id).0);
        let odd = odd.get(k as usize);
        let (title, artist) = odd.copied().unwrap_or((i.title, i.artist));
        let path = if odd.is_some() || k > 60 { format!("/gone/{k}.mp3") } else { path };
        let title = if k > 60 { format!("{title} {k}") } else { title.into() };
        for t in 0..days {
            let when = Date { year: 2026, month: 7, day: 1 + t as u8 % 31, hour: 20, min: t as u8 % 60, sec: 0 };
            heard(&card, &Heard::new(&path, &title, artist, i.ms / 1000, 0, when), when).unwrap();
        }
    }
    for i in 1..6 {
        card.put(&format!("/3ds/Fliptune/Drawer/2026-07/070{i}-1200.txt"), "여름".as_bytes().to_vec());
    }
    card
}
fn main() {
    looks_with("chart", card, |_, on| {
        let new = || ft_table::page(page::CHART).unwrap();
        let mut d = on(new());
        d.wait(900);
        d.shot("december");
        d.eyes("eyes-december");
        d.tap(260.0, 188.0);
        d.wait(300);
        d.shot("counts");
        d.press(Keys::LEFT);
        d.strip("slide", 6, 64);
        d.wait(700);
        d.shot("november");
        d.eyes("eyes-november");
        d.press(Keys::LEFT);
        d.wait(900);
        d.shot("october");
        d.eyes("eyes-october");
        d.press(Keys::LEFT);
        d.wait(900);
        d.press(Keys::DOWN);
        d.wait(100);
        d.shot("september");
        d.eyes("eyes-september");
        d.press(Keys::LEFT);
        d.wait(900);
        d.shot("two");
        d.tap(30.0, 20.0);
        d.wait(900);
        d.shot("year");
        d.tap(30.0, 20.0);
        d.wait(900);
        d.tap(30.0, 20.0);
        d.wait(900);
        d.tap(191.0, 20.0);
        d.wait(1500);
        d.shot("july");
        d.stroke(&[(90.0, 150.0), (90.0, 60.0)], 200);
        d.wait(1500);
        d.tap(90.0, 90.0);
        d.wait(300);
        d.shot("further");
        d.press(Keys::UP);
        d.wait(400);
        d.press(Keys::UP);
        d.wait(400);
        d.shot("thing");
    });
    looks_with("chart-empty", Mem::new, |_, on| {
        let mut d = on(ft_table::page(page::CHART).unwrap());
        d.wait(900);
        d.shot("empty");
    });
}
