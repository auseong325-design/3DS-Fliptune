// SPDX-License-Identifier: GPL-3.0-only
//! Lyrics timing in all its states: `cargo run --release -p ft-table --example words ko`
mod common;
use common::looks_with;
use ft_base::files::Mem;
use ft_table::page;
use ft_view::{Keys, Model};

fn main() {
    looks_with("words", Mem::new, |look, on| {
        let ko = look.korean;
        let text = if ko {
            "불 꺼진 정류장에 앉아\n마지막 버스를 기다려\n\n창가에 네가 웃던 자리\n아직도 따뜻한 것 같아\n여름 끝의 버스는 천천히 우리 동네를 지나 바다까지 갔었지, 그날처럼\n돌아오지 않을 노래를\n흥얼거리며\n"
        } else {
            "Sitting at the stop without a light\nWaiting for the last bus tonight\n\nThere is the window where you smiled\nIt still feels warm to me\nThe bus of the end of summer went slowly through our town and down to the sea, like that day\nHumming a song\nthat will not return\n"
        };
        let demo = ft_view::demo::Demo::new();
        let file = demo.file_of(demo.now().id).0;
        let start = |lrc: Option<&str>| {
            let mut d = on(ft_table::page(page::WORDS).unwrap());
            // the page once more, with this card and without words inside of the song
            d.page = ft_table::page(page::WORDS).unwrap();
            d.demo.lyrics = false;
            d.card.put(&file, vec![0; 64]);
            if let Some(t) = lrc {
                d.card.put(&(file.rsplit_once('.').unwrap().0.to_string() + ".lrc"), t.as_bytes().to_vec());
            }
            d.wait(500);
            d
        };
        let mut d = start(Some(text));
        d.shot("untimed");
        for _ in 0..3 {
            d.press(Keys::A);
            d.wait(1700);
        }
        d.shot("three");
        d.press(Keys::A);
        d.strip("stamp", 6, 32);
        d.wait(1500);
        d.press(Keys::A);
        d.wait(600);
        d.press(Keys::LEFT);
        d.shot("earlier");
        d.wait(900);
        d.tap(if look.left { 284.0 } else { 208.0 }, 186.0);
        d.wait(300);
        d.shot("menu");
        d.press(Keys::B);
        d.wait(300);
        d.press(Keys::X);
        d.wait(400);
        d.shot("back");
        d.press(Keys::Y);
        d.wait(300);
        d.press(Keys::A);
        d.wait(400);
        d.shot("text");
        let mut d = start(None);
        d.wait(2000);
        d.shot("none");

        let mut d = on(ft_table::page(page::WORDS).unwrap());
        d.wait(1500);
        d.shot("locked");
    });
}
