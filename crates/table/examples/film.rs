// SPDX-License-Identifier: GPL-3.0-only
//! The shelf of films, the recorder and the remote in all their states, in shots/film/:
//!     cargo run --release -p ft-table --example film [ko|en|ko-large-left|en-large] [name]
mod common;
#[path = "../../video/tests/made/mod.rs"]
mod made;
use common::{looks_with, Desk};
use ft_base::{Error, Mem};
use ft_table::page;
use ft_view::{
    model::{Pair, Reeling, Screen},
    Keys,
};

const NAMES: [&str; 14] = [
    "/Movies/여름 바다 2019.mp4",
    "/Movies/할머니 댁에서.mkv",
    "/Movies/School play.avi",
    "/Movies/등대까지 가는 길.mp4",
    "/Movies/The long way home from the station, part two (director's cut, with a new ending).mp4",
    "/Movies/첫눈.dpg",
    "/Movies/Garden 03.3gp",
    "/Movies/운동회.mpg",
    "/Movies/Boats.webm",
    "/Movies/세상에서가장긴제목을가진아무도끝까지본적이없는영화.mp4",
    "/Movies/졸업식.mov",
    "/Movies/Night train.ts",
    "/Movies/생일 1997.avi",
    "/Movies/Kite.m4v",
];
/// Words that lie beside the fourth film
fn card() -> Mem {
    let card = Mem::new();
    let srt = "1\n00:00:01,000 --> 00:59:00,000\n저 불빛이 보이면 거의 다 온 거야.\n그때까지만 걷자.\n";
    card.put("/Movies/등대까지 가는 길.srt", srt.as_bytes().to_vec());
    card.put("/Movies/Home_video_2008-08-24_1080p.avi", made::sized(3, (1920, 1080)));
    card.put("/Movies/Home_video_2008-08-24_1080p.mp4", made::avi(3, 320));
    for (i, name) in NAMES.iter().enumerate().filter(|n| !n.1.contains("Night")) {
        let mut film = made::avi(40 + 7 * i as u32, 320);
        if name.contains("등대") {
            // as long as the one that the player shows
            let at = film.windows(4).position(|w| w == b"vids").unwrap() + 32;
            film[at..at + 4].copy_from_slice(&(5_820 * made::FPS).to_le_bytes());
        }
        if name.contains("생일") {
            // more than an old console decodes at its full size
            film = made::sized(1_300, (640, 480));
        }
        card.put(name, film);
    }
    card
}
fn film() -> Screen {
    Screen {
        len_ms: 5_820_000,
        size: (400, 224),
        tex: (512, 256),
        shape: (1, 1),
        fps: 2_400,
        pair: Pair::None,
        best: (400, 240, ""),
        sounds: vec!["ko".into(), "en".into(), "ja".into()],
        ..Screen::default()
    }
}
fn shelf(d: &mut Desk, n: usize) {
    let mut names: Vec<(String, u32)> =
        NAMES.iter().take(n).enumerate().map(|(i, s)| (s.to_string(), 90_000_000 + i as u32)).collect();
    names.sort_by(|a, b| a.0.cmp(&b.0));
    d.demo.films = names;
    d.demo.reel = film();
    d.wait(300);
}
fn choose(d: &mut Desk, name: &str) {
    let at = d.demo.films.iter().position(|f| f.0.contains(name)).unwrap();
    d.press(Keys::UP);
    for _ in 0..NAMES.len() {
        d.press(Keys::UP);
    }
    for _ in 0..at {
        d.press(Keys::DOWN);
    }
    d.wait(300);
}
fn play(d: &mut Desk) {
    d.press(Keys::A);
    d.wait(1300);
}
fn main() {
    looks_with("film", card, |_, on| {
        let new = || ft_table::page(page::FILM).unwrap();
        let mut d = on(new());
        d.wait(300);
        d.shot("empty");
        d.demo.status.scan = Some(Default::default());
        d.wait(100);
        d.shot("scans");
        d.demo.status.scan = None;
        shelf(&mut d, 1);
        d.shot("one");
        shelf(&mut d, 14);
        d.shot("shelf");
        d.wait(600);
        d.shot("print");
        choose(&mut d, "등대");
        d.strip("print-comes", 8, 60);
        d.shot("chosen");
        d.press(Keys::A);
        d.strip("in", 8, 130);
        d.wait(400);
        d.shot("plays");
        d.press(Keys::RIGHT);
        for _ in 0..20 {
            d.press(Keys::RIGHT);
        }
        d.press(Keys::A);
        d.wait(100);
        d.shot("stands");
        d.hold(150.0, 24.0, 80);
        d.hold(196.0, 24.0, 160);
        d.shot("looks");
        d.wait(100);
        d.hold(154.0, 105.0, 60);
        d.shot("pressed");
        d.wait(100);
        d.tap(34.0 + 6.0, 163.0);
        d.tap(130.0 + 6.0, 163.0);
        d.tap(274.0 + 6.0, 163.0);
        d.shot("wide");
        d.tap(178.0 + 6.0, 163.0);
        d.wait(300);
        d.shot("depth");
        d.press(Keys::B);
        d.wait(300);
        d.tap(82.0 + 6.0, 163.0);
        d.wait(300);
        d.shot("sounds");
        d.press(Keys::B);
        d.wait(300);
        d.press(Keys::Y);
        d.wait(400);
        d.shot("sheet");
        d.press(Keys::B);
        d.wait(3000);
        d.strip("dark", 6, 90);
        d.shot("dark");
        d.press(Keys::B);
        d.strip("out", 6, 110);
        d.wait(500);
        d.shot("begun");
        d.press(Keys::Y);
        d.wait(400);
        d.shot("shelf-sheet");
        d.press(Keys::B);
        d.wait(300);
        choose(&mut d, "생일");
        d.wait(300);
        d.shot("half");
        choose(&mut d, "part two");
        d.demo.reel = Screen { state: Reeling::Heavy, size: (1280, 720), ..film() };
        play(&mut d);
        d.wait(700);
        d.shot("heavy");
        choose(&mut d, "Night");
        d.demo.reel = Screen { state: Reeling::Failed(Error::Bad("film")), ..film() };
        play(&mut d);
        d.wait(700);
        d.shot("broken");
        d.demo.reel = Screen { state: Reeling::Failed(Error::TooHeavy), ..film() };
        play(&mut d);
        d.wait(700);
        d.shot("slow");
        choose(&mut d, "세상");
        d.demo.reel = Screen { size: (320, 240), len_ms: 61_000, sounds: vec![], ..film() };
        play(&mut d);
        d.wait(200);
        d.shot("old");
        d.demo.film.as_mut().unwrap().0.ms = 60_950;
        d.wait(300);
        d.shot("end");
        d.press(Keys::A);
        d.demo.film.as_mut().unwrap().0.seen = false;
        d.wait(900);
        d.shot("waits");
        d.press(Keys::B);
        d.wait(700);
        d.demo.films.clear();
        d.wait(100);
        d.shot("gone");
        // One desk makes one set of contact sheets. Give each profile a fresh shelf entry.
        for (name, fast) in [("limit-old", false), ("limit-new", true)] {
            d.demo.status.new = fast;
            d.demo.films = vec![("/Movies/Home_video_2008-08-24_1080p.avi".into(), 100_000 + fast as u32)];
            d.wait(800);
            d.shot(name);
            d.press(Keys::A);
            d.wait(400);
            d.shot(&format!("{name}-menu"));
            d.press(Keys::B);
            d.wait(500);
            d.demo.films.push(("/Movies/Home_video_2008-08-24_1080p.mp4".into(), 40_000));
            d.wait(800);
            d.press(Keys::A);
            d.wait(400);
            d.shot(&format!("{name}-other"));
            d.press(Keys::B);
            d.demo.films.clear();
            d.wait(500);
        }
    });
}
