// SPDX-License-Identifier: GPL-3.0-only
//! The mixtape in all its states, in shots/mix/:
//!     cargo run --release -p ft-table --example mix [ko|en|ko-large-left|en-large] [name]
mod common;
use common::{looks_with, Desk};
use ft_base::Mem;
use ft_table::page;
use ft_view::{demo::Demo, toy::Given, Keys, Model};

/// Tapes that somebody has made, two of them on a DSi with the same card
fn tapes() -> Mem {
    let d = Demo::new();
    let card = Mem::new();
    let list = |label: &str, a: &[u32], b: &[u32]| {
        let mut s = format!("#EXTM3U\n{label}\n");
        for (k, side) in [a, b].into_iter().enumerate() {
            if k == 1 && !b.is_empty() {
                s += "#DSI-SIDE:B\n";
            }
            for &i in side {
                let n = d.info(i);
                s += &format!("#EXTINF:{},{}\n{}\n", n.ms / 1000, n.title, d.file_of(i).0);
            }
        }
        s
    };
    let own = "/3ds/Fliptune/Drawer/Mixtapes";
    let all = [
        (
            own,
            "여름밤 산책",
            "#PLAYLIST:여름밤 산책\n#DSI-TAPE:kind=C60,side=A,color=0,to=지우,date=2026.8.2",
            &[0u32, 5, 9, 14, 21, 3, 11][..],
            &[7u32, 2, 17, 30][..],
        ),
        (
            own,
            "겨울에 듣는 것",
            "#PLAYLIST:겨울에 듣는 것\n#DSI-TAPE:kind=C90,side=A,color=1,date=2025.12.21",
            &[33, 34, 35, 36],
            &[12, 13],
        ),
        (
            own,
            "Songs for the drive home",
            "#PLAYLIST:Songs for the drive home\n#DSI-TAPE:kind=C60,side=A,color=3,date=2026.5.9",
            &[24, 25, 26, 27, 28],
            &[],
        ),
        (own, "2026-10-11", "#DSI-TAPE:kind=C60,side=A,color=2,date=2026.10.11", &[40, 41], &[]),
        (
            "/Drawer/Mixtapes",
            "바다 가는 길",
            "#PLAYLIST:바다 가는 길\n#DSI-TAPE:kind=CD80,side=A,color=1,date=2008.7.12",
            &[1, 2, 3, 4],
            &[],
        ),
    ];
    for (dir, name, label, a, b) in all {
        card.put(&format!("{dir}/{name}.m3u8"), list(label, a, b).into_bytes());
    }
    card
}
/// Tapes as they seldom are: long names, names from right to left, one that nobody can read
fn odd() -> Mem {
    let card = tapes();
    let own = "/3ds/Fliptune/Drawer/Mixtapes";
    let long = "비 오는 날 정류장에서 한참 동안 들은 노래들만 모아서 만든 아주 긴 이름의 테이프";
    let names = [
        ("שירים של לילה", "מישהו"),
        ("夜のうた", "だれか"),
        ("A Very Long Title of a Song That Goes On and On Without an End", "Somebody and the Others"),
        (long, "세상에서 가장 긴 이름을 가진 밴드와 친구들"),
    ];
    let mut s = format!("#EXTM3U\n#PLAYLIST:{long}\n#DSI-TAPE:kind=C60,side=A,color=2,to=아주 긴 이름을 가진 내 오래된 친구에게,date=2026.1.31\n");
    for (k, (t, a)) in names.iter().enumerate() {
        s += &format!("#EXTINF:{},{a} - {t}\n/gone/{k}.mp3\n", 200 + 1700 * (k == 2) as u32);
    }
    card.put(&format!("{own}/{long}.m3u8"), s.into_bytes());
    let label = "#PLAYLIST:שירים של לילה\n#DSI-TAPE:kind=C46,side=A,color=1,to=שרה,date=2026.3.3";
    card.put(&format!("{own}/שירים.m3u8"), format!("#EXTM3U\n{label}\n#EXTINF:200,שיר\n/gone/a.mp3\n").into_bytes());
    card.put(&format!("{own}/2026-12-24.m3u8"), vec![0xffu8; 300]);
    card
}
fn open(d: &mut Desk, row: usize) {
    d.tap(150.0, 20.0 + 27.0 * row as f32);
    d.wait(200);
    d.press(Keys::A);
    d.wait(600);
}
/// The pen goes along these places and stays on the glass.
fn drag(d: &mut Desk, way: &[(f32, f32)], ms: u32) {
    for w in way.windows(2) {
        for i in 0..ms / 16 {
            let k = i as f32 / (ms / 16) as f32;
            d.hold(w[0].0 + (w[1].0 - w[0].0) * k, w[0].1 + (w[1].1 - w[0].1) * k, 16);
        }
    }
}
fn main() {
    looks_with("mix", tapes, |_, on| {
        let new = || ft_table::page(page::MIX).unwrap();
        let mut d = on(new());
        d.wait(500);
        d.shot("pile");
        d.hold(150.0, 128.0, 60);
        d.strip("draw", 6, 48);
        d.wait(300);
        d.tap(180.0, 188.0);
        d.strip("open", 6, 48);
        d.wait(300);
        d.shot("paper");
        d.tap(130.0, 188.0);
        d.wait(100);
        d.demo.obey(&ft_view::Intent::Seek(100_000));
        d.wait(900);
        d.shot("plays");
        d.eyes("eyes-plays");
        // a song to another line
        d.stroke(&[(294.0, 47.0), (290.0, 70.0), (288.0, 110.0)], 160);
        d.wait(300);
        d.hold(294.0, 95.0, 60);
        drag(&mut d, &[(294.0, 95.0), (280.0, 80.0), (270.0, 62.0)], 120);
        d.shot("carry");
        d.wait(300);
        drag(&mut d, &[(294.0, 95.0), (200.0, 60.0), (104.0, 22.0)], 160);
        d.shot("across");
        d.wait(400);
        d.tap(104.0, 20.0);
        d.strip("turn", 8, 64);
        d.wait(400);
        d.shot("side-b");
        d.tap(100.0, 70.0);
        d.wait(400);
        d.shot("song");
        d.press(Keys::B);
        d.wait(300);
        d.press(Keys::Y);
        d.wait(400);
        d.shot("more");
        d.press(Keys::B);
        d.wait(300);
        d.press(Keys::X);
        d.wait(400);
        d.shot("title");
        d.press(Keys::B);
        d.wait(300);
        // too much for the side
        d.page.given(Given::Songs((0..9).collect()));
        d.wait(900);
        d.shot("too-much");
        d.press(Keys::B);
        d.wait(600);
        open(&mut d, 3);
        d.shot("cd");
        d.eyes("eyes-cd");

        // the first tape of all
        d.page = new();
        d.wait(500);
        open(&mut d, 1);
        d.shot("first");
        d.card.paths().iter().for_each(|p| ft_base::Files::remove(&*d.card, p).unwrap());
        d.page = new();
        d.wait(500);
        d.shot("new");
    });
    looks_with("mix-odd", odd, |_, on| {
        let new = || ft_table::page(page::MIX).unwrap();
        let mut d = on(new());
        d.wait(500);
        for n in 0..8 {
            d.shot(&format!("pile-{n}"));
            d.press(Keys::DOWN);
            d.wait(500);
        }
    });
    looks_with("mix-full", tapes, |_, on| {
        let new = || ft_table::page(page::MIX).unwrap();
        let mut d = on(new());
        d.wait(500);
        d.press(Keys::DOWN);
        d.wait(300);
        d.pulled = true;
        d.page.given(Given::Songs((0..3).collect()));
        d.wait(4000);
        d.shot("not-saved");
        d.press(Keys::B);
        d.wait(1500);
        d.shot("not-saved-pile");
        // the card is out before the pile was read
        d.page = new();
        d.wait(2500);
        d.shot("pulled");
        d.page.given(Given::Songs((0..3).collect()));
        d.wait(4000);
        d.shot("pulled-tape");
    });
}
