// SPDX-License-Identifier: GPL-3.0-only
//! The notepad in all its states: `cargo run --release -p ft-table --example memo ko`
mod common;
use common::{looks, looks_with, odd_things, two_years, Desk};
use ft_table::page;
use ft_view::{toy::Given, Keys};

const MENU: (f32, f32) = (285.0, 28.0);

/// A line of the note with choices, counted from 0
fn choose(d: &mut Desk, line: usize) {
    d.press(Keys::Y);
    d.wait(300);
    pick(d, line);
}
fn pick(d: &mut Desk, line: usize) {
    (0..line).for_each(|_| d.press(Keys::DOWN));
    d.press(Keys::A);
    d.wait(300);
}
fn main() {
    looks("memo", |look, on| {
        let ko = look.korean;
        let rtl = !ko && common::from_right();
        let mut d = on(ft_table::page(page::NOTE).unwrap());
        d.wait(400);
        d.shot("blank");
        let list = if ko {
            "장 볼 것\n[x] 우유\n[ ] 달걀 열 개\n[ ] 딸기잼, 버터\n\n저녁에 듣고 싶은 노래를 적어 둔다. 버스에서 들은 그 노래의 이름은 무엇이었을까?"
        } else if rtl {
            "רשימת קניות\n[x] חלב\n[ ] עשר ביצים (L)\n[ ] ריבת תות, 2 חמאות\n2026\n\nשירים שצריך לחפש: השיר ששמעתי באוטובוס, Slow Piano, עם הפסנתר האיטי בהתחלה."
        } else {
            "Shopping\n[x] Milk\n[ ] Ten eggs\n[ ] Strawberry jam, butter\n\nSongs to look for: the one from the bus, with the slow piano at the beginning."
        };
        d.page.given(Given::Text(list.into()));
        d.wait(400);
        d.shot("written");
        if std::env::args().nth(2).as_deref() == Some("return") {
            d.press(Keys::B);
            d.wait(600);
            d.page = d.page.bookmark().unwrap_or_else(|| ft_table::page(page::NOTE).unwrap());
            d.wait(900);
            d.shot("return");
            return;
        }
        d.tap(if rtl { 320.0 - MENU.0 } else { MENU.0 }, MENU.1);
        d.wait(300);
        d.shot("menu");
        d.press(Keys::B);
        d.wait(300);
        d.press(Keys::X);
        d.wait(80);
        d.shot("comes-down");
        d.wait(400);
        d.shot("paper");
        d.stroke(&[(60.0, 105.0), (200.0, 122.0)], 300);
        d.wait(100);
        d.shot("marked");
        d.press(Keys::X);
        d.wait(400);
        // the keys without the pen
        d.pad = (1.0, 0.0);
        d.wait(420);
        d.pad = (0.0, -1.0);
        d.wait(64);
        d.pad = (0.0, 0.0);
        d.frame(None, Keys::A);
        d.shot("by-the-pad");
        d.wait(200);
        for name in ["letter-squares", "blank-paper", "grid"] {
            choose(&mut d, 3);
            d.shot(&format!("menu-{name}"));
            d.press(Keys::B);
            d.wait(300);
            d.shot(name);
            if name == "letter-squares" {
                d.press(Keys::X);
                d.wait(500);
                d.shot("squares-below");
                d.press(Keys::X);
                d.wait(500);
            }
        }
        choose(&mut d, 3);
        d.press(Keys::B);
        d.wait(300);
        d.press(Keys::A);
        let long: String = (1..40).map(|n| if ko { format!("{n}번째 줄\n") } else { format!("Line {n}\n") }).collect();
        d.page.given(Given::Text(long));
        d.wait(96);
        d.shot("turns");
        d.wait(400);
        d.shot("long");
        d.press(Keys::X);
        d.wait(500);
        d.shot("long-below");
        d.press(Keys::X);
        choose(&mut d, 1);
        d.wait(200);
        d.shot("find");
    });
    if std::env::args().nth(2).as_deref() == Some("return") {
        return;
    }
    looks_with("memo-photo", two_years, |_, on| {
        let mut d = on(ft_table::page(page::NOTE).unwrap());
        d.page.given(Given::File("/3ds/Fliptune/Drawer/2025-08/0831-1111.txt".into()));
        d.wait(900);
        d.shot("read");
        d.press(Keys::X);
        d.wait(500);
        choose(&mut d, 3);
        d.page.given(Given::File("/3ds/Fliptune/Drawer/2026-08/0830-2022.png".into()));
        d.wait(1500);
        d.shot("photo");
        d.press(Keys::X);
        d.wait(96);
        d.shot("photo-moves");
        d.wait(500);
        d.shot("photo-below");
        d.press(Keys::Y);
        d.wait(300);
        d.shot("menu-photo");
        pick(&mut d, 3);
        d.wait(400);
        d.shot("photo-gone");
    });
    looks_with("memo-card", odd_things, |_, on| {
        for (name, file) in [("read", "2026-12/1220-0900.txt"), ("wrong", "2026-12/1221-0900.png")] {
            let mut d = on(ft_table::page(page::NOTE).unwrap());
            d.page.given(Given::File(format!("/3ds/Fliptune/Drawer/{file}")));
            d.wait(900);
            d.shot(name);
            d.press(Keys::X);
            d.wait(600);
            d.shot(&format!("{name}-keys"));
        }
    });
}
