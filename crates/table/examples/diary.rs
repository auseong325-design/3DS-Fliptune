// SPDX-License-Identifier: GPL-3.0-only
//! Exercise book at Christmas, using the keyboard, the stamp box and each of the photo mounts.
mod common;
use common::Desk;
use ft_view::{toy::Given, Keys};

fn choose(d: &mut Desk, n: usize) {
    for _ in 0..n {
        d.press(Keys::DOWN)
    }
    d.press(Keys::A);
    d.wait(300);
}
fn menu(d: &mut Desk, n: usize) {
    d.press(Keys::Y);
    d.wait(240);
    choose(d, n);
}
fn colour(d: &mut Desk, n: usize) {
    d.tap(237., 220.);
    d.wait(350);
    d.tap(24. + (n % 12) as f32 * 24.6, if n < 12 { 26. } else { 90. });
    d.wait(320);
}
fn sea(d: &mut Desk) {
    colour(d, 7);
    for j in 0..4 {
        let y = 128. + j as f32 * 8.;
        let wave: Vec<_> = (0..30).map(|i| (46. + i as f32 * 8., y + (i as f32 * 1.2).sin() * 2.)).collect();
        d.stroke(&wave, 24);
        d.wait(100);
    }
    colour(d, 19);
    d.stroke(&[(102., 112.), (126., 132.), (183., 132.), (205., 110.), (103., 112.)], 100);
    d.wait(80);
    d.stroke(&[(152., 110.), (152., 49.), (151., 111.)], 160);
    d.wait(80);
    colour(d, 13);
    d.stroke(
        &[(145., 59.), (108., 102.), (145., 102.), (145., 60.), (119., 97.), (137., 94.), (140., 76.), (129., 94.)],
        88,
    );
    d.wait(80);
    colour(d, 2);
    d.stroke(&[(159., 54.), (194., 102.), (159., 102.), (159., 54.), (163., 93.), (180., 96.), (164., 70.)], 82);
    d.wait(100);
    let sun: Vec<_> = (0..68)
        .map(|j| {
            let a = j as f32 * 0.47;
            let r = j as f32 * 0.24;
            (235. + r * a.cos(), 65. + r * a.sin())
        })
        .collect();
    d.stroke(&sun, 20);
    d.wait(100);
    colour(d, 18);
    for (x, y) in [(71., 77.), (92., 59.), (207., 88.)] {
        d.stroke(&[(x, y), (x + 5., y + 4.), (x + 11., y - 1.)], 64);
        d.wait(100);
    }
}
fn main() {
    common::looks("diary", |look, open| {
        let mut d = open(ft_table::diary::new());
        d.wait(16);
        d.strip("opens", 8, 80);
        d.wait(500);
        d.shot("blank");
        d.tap(310., 100.);
        d.wait(140);
        d.shot("slides");
        d.wait(400);
        d.shot("paper");
        d.press(Keys::X);
        d.wait(500);
        sea(&mut d);
        d.shot("picture");
        d.tap(if common::from_right() { 204. } else { 116. }, 179.);
        d.wait(300);
        d.press(Keys::Y);
        d.wait(260);
        d.shot("menu");
        d.press(Keys::B);
        d.wait(300);
        d.press(Keys::A);
        d.wait(400);
        d.page.given(Given::Text(
            if look.korean {
                " 아빠랑 바다에 갔다.\n 빨간 돛이 꼭 수박 같다.\n 갈매기도 12마리 봤다."
            } else if common::from_right() {
                "היום ראינו סירה עם מפרש אדום. ספרתי 12 שחפים ליד המזח."
            } else if std::env::var_os("FT_KANA").is_some() {
                " きょう、うみに いった。\n あかい 帆が すいか みたい。\n かもめを 12わ 見た。"
            } else {
                "We saw a boat with a red sail. I counted 12 gulls. Dad said I counted one of them twice."
            }
            .into(),
        ));
        d.wait(180);
        d.shot("keys");
        d.press(Keys::B);
        d.wait(500);
        d.shot("written");
        menu(&mut d, 2);
        d.shot("ready-choice");
        choose(&mut d, 0);
        d.shot("ready");
        d.tap(232., 156.);
        d.wait(600);
        d.shot("marked");
        d.eyes("book");
        // by hand on the squares, and rubbed out again
        d.tap(78., 220.);
        d.wait(300);
        d.stroke(&[(60., 170.), (80., 160.), (96., 172.), (120., 158.), (140., 170.)], 200);
        d.wait(300);
        d.shot("by-hand");
        menu(&mut d, 6);
        d.wait(500);
        d.shot("dates");
        d.press(Keys::LEFT);
        d.press(Keys::A);
        d.wait(60);
        d.strip("leaf", 8, 70);
        d.wait(900);
        d.shot("other");
        d.press(Keys::RIGHT);
        d.wait(1500);
        d.shot("again");
        menu(&mut d, 7);
        d.shot("bin");
        d.press(Keys::B);
        d.wait(400);
        d.press(Keys::LEFT);
        d.wait(2500);
        d.press(Keys::LEFT);
        d.wait(2500);
        d.shot("shut");
        d.press(Keys::X);
        d.wait(400);
        d.page.given(Given::Text("x".into()));
        for (x, y) in [(60., 116.), (220., 84.), (160., 116.)] {
            d.tap(x, y);
        }
        d.wait(100);
        d.shot("name");
    });
}
