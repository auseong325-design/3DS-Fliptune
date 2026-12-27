// SPDX-License-Identifier: GPL-3.0-only
//! cargo run -p ft-table --example voice [ko|en|ko-large-left|en-large]
mod common;
use common::{looks_with, Desk};
use ft_base::{Files, Mem};
use ft_drawer::voice::{write, Format};
use ft_view::Keys;

fn menu(d: &mut Desk, j: usize) {
    d.press(Keys::Y);
    d.wait(200);
    if j == 5 {
        d.press(Keys::UP)
    } else {
        for _ in 0..j {
            d.press(Keys::DOWN)
        }
    }
    d.press(Keys::A);
    d.wait(200);
}
fn main() {
    looks_with("voice", Mem::new, |look, on| {
        let mut d = on(ft_table::voice::new());
        let shift = if look.left { 90. } else { 0. };
        d.page = ft_table::voice::new();
        d.may = (false, false);
        d.wait(80);
        d.shot("reading");
        d.may = (true, true);
        d.wait(400);
        d.shot("empty");
        d.demo.breath = Some(3200);
        d.hold(shift + 40., 164., 90);
        d.shot("press");
        d.strip("latch", 4, 40);
        d.wait(80);
        for j in 0..92 {
            d.demo.breath = Some(((j * 13 % 35 + 1) * 210 * (1 + j % 4)) as i16);
            d.wait(62);
        }
        d.shot("record");
        d.strip("reels", 5, 65);
        d.may = (true, false);
        d.press(Keys::A);
        d.shot("writing");
        d.may = (true, true);
        d.wait(1800);
        d.shot("one");
        d.stroke(&[(23., 20.), (84., 20.)], 192);
        d.stroke(&[(297., 20.), (261., 20.)], 180);
        d.shot("trim");
        d.stroke(&[(84., 20.), (161., 20.)], 192);
        d.shot("middle");
        d.stroke(&[(161., 20.), (84., 20.)], 192);
        d.eyes("stereo");
        d.press(Keys::X);
        d.wait(32);
        d.shot("play");
        d.wait(850);
        d.press(Keys::Y);
        d.wait(240);
        d.shot("more");
        d.press(Keys::A);
        d.wait(200);
        d.shot("effects");
        d.press(Keys::DOWN);
        d.press(Keys::A);
        d.wait(600);
        d.shot("slow");
        for (mode, x) in [("fast", 101.), ("normal", 69.)] {
            d.tap(shift + x, 62.);
            d.wait(500);
            d.shot(mode)
        }
        for (mode, n) in [("back", 3), ("robot", 1)] {
            menu(&mut d, 0);
            for _ in 0..n {
                d.press(Keys::DOWN)
            }
            d.press(Keys::A);
            d.wait(450);
            d.shot(mode);
        }
        menu(&mut d, 3);
        d.shot("tape-menu");
        d.press(Keys::A);
        d.wait(220);
        if look.korean {
            for (x, y) in [(25., 77.), (280., 110.)] {
                d.tap(x, y)
            }
        } else {
            for (x, y) in [(114., 76.), (40., 110.), (235., 77.), (220., 143.)] {
                d.tap(x, y)
            }
        }
        d.shot("rename");
        d.press(Keys::X);
        d.wait(450);
        menu(&mut d, 3);
        d.press(Keys::DOWN);
        d.press(Keys::A);
        d.wait(480);
        d.shot("pin");
        menu(&mut d, 3);
        d.press(Keys::UP);
        d.press(Keys::A);
        d.wait(200);
        d.shot("bin");
        d.press(Keys::B);
        d.wait(350);
        let mut bytes = vec![];
        write(
            16000,
            Format::Ima,
            &(0..32768).map(|i| ((i * 2721 % 41000 - 20500) * (i / 1200 % 7) / 7) as i16).collect::<Vec<_>>(),
            |p| {
                bytes.extend_from_slice(p);
                Ok(())
            },
        )
        .unwrap();
        let index = "/3ds/Fliptune/Drawer/2026-12/month.ini";
        let mut ini = String::from_utf8(d.card.read(index, 65536).unwrap()).unwrap();
        for (j, name) in [
            "소나기",
            "Wind chimes",
            "الغروب",
            "모두가 잠든 밤의 기차 소리를 담아 본 날",
            "자전거",
            "Fireflies",
            "12월",
        ]
        .into_iter()
        .enumerate()
        {
            let file = format!("12{:02}-1230.wav", 24 - j);
            d.card.put(&format!("/3ds/Fliptune/Drawer/2026-12/{file}"), bytes.clone());
            ini += &format!("[{file}]\nkind=voice\nfrom=voice:{name}\n");
        }
        d.card.put("/3ds/Fliptune/Drawer/2026-12/month.ini", ini.into_bytes());
        menu(&mut d, 5);
        d.wait(1300);
        d.press(Keys::UP);
        d.wait(300);
        d.shot("shelf");
        d.stroke(&[(250., 88.), (76., 92.)], 260);
        d.wait(200);
        d.shot("next");
        d.stroke(&[(76., 88.), (250., 92.)], 260);
        d.wait(200);
        for _ in 0..4 {
            d.press(Keys::RIGHT)
        }
        d.wait(420);
        d.shot("long");
        d.press(Keys::A);
        d.wait(200);
        d.shot("stack");
        d.may = (true, false);
        menu(&mut d, 1);
        d.shot("copying");
        d.may = (true, true);
        d.wait(1800);
        d.press(Keys::UP);
        d.wait(240);
        d.shot("again");
        d.press(Keys::A);
        d.wait(240);
        d.pulled = true;
        menu(&mut d, 5);
        d.wait(300);
        d.shot("removed");
        d.pulled = false;
        d.refuses = |call| call == "write_at";
        d.press(Keys::A);
        d.wait(2000);
        d.shot("write-failed");
        capacity(&mut d, 0);
        capacity(&mut d, 27 * 1024 * 1024);
    });
}

// Feed only the first card queries through a worker reporting no free clusters.
fn capacity(d: &mut Desk, bytes: u64) {
    use ft_base::{Entry, Error, Files, Res, Source};
    use ft_view::{
        scene::Moment,
        work::{Bench, Go},
        Input, Intent,
    };
    struct Empty(u64);
    impl Files for Empty {
        fn open(&self, _: &str) -> Res<Box<dyn Source>> {
            Err(Error::Missing)
        }
        fn size(&self, _: &str) -> Res<u64> {
            Err(Error::Missing)
        }
        fn list(&self, _: &str, _: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
            Ok(())
        }
        fn write(&self, _: &str, _: &[u8]) -> Res<()> {
            Err(Error::Full)
        }
        fn write_at(&self, _: &str, _: u64, _: &[u8]) -> Res<()> {
            Err(Error::Full)
        }
        fn remove(&self, _: &str) -> Res<()> {
            Err(Error::Missing)
        }
        fn rename(&self, _: &str, _: &str) -> Res<()> {
            Err(Error::Missing)
        }
        fn make_dir(&self, _: &str) -> Res<()> {
            Err(Error::Full)
        }
        fn free(&self) -> Res<u64> {
            Ok(self.0)
        }
    }
    d.page = ft_table::voice::new();
    d.refuses = |_| false;
    let mut out = vec![];
    let m = Moment { model: &d.demo, dt: 0.016, time: 0., tilt: (0., 0.), depth: 0. };
    d.page.step(&m, &Input::default(), &mut out);
    let card = Empty(bytes);
    let bench = Bench::new(&card, (true, true), d.demo.status.date, 10000, false);
    for o in out {
        if let Intent::Work(job) = o {
            for _ in 0..16 {
                if job.step(&bench) == Go::Over {
                    break;
                }
            }
        }
    }
    d.wait(300);
    if bytes == 0 {
        d.press(Keys::A);
        d.shot("full");
    } else {
        d.shot("ready");
        d.press(Keys::Y);
        d.wait(200);
        d.shot("empty-menu");
        d.press(Keys::A);
        d.wait(200);
        d.shot("quality");
        d.press(Keys::DOWN);
        d.press(Keys::A);
        d.wait(200);
        d.shot("high");
        d.press(Keys::UP);
        d.wait(200);
        d.shot("empty-shelf");
    }
}
