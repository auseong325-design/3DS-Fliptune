// SPDX-License-Identifier: MIT
//! Pictures of the savers and the water clock: `cargo run -p ft-view --example savers [name]`, into `shots/savers/`.
use ft_draw::{Font, Group, List, Rgba, Tex, Type};
use ft_soft::{Chip, Image, Level, Pic};
use ft_view::{
    art,
    demo::Demo,
    model::{Model, Playing},
    scene::{
        crates::Dress,
        saver::{Kind, Saver},
        Moment,
    },
    skin,
    words::{ENGLISH, KOREAN},
    Input, Setting, View,
};
use std::path::Path;

fn asset(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets").join(name)).unwrap()
}
const FONTS: [&str; 5] = ["small", "body", "bold", "title", "pen"];
/// One of the covers for the demo, as large as the shell makes them
fn cover(n: usize) -> Pic {
    let covers = Group::parse(asset("demo.ftg")).unwrap();
    let cover = Pic::read(&covers.entries[n], covers.bytes(&covers.entries[n]));
    let points = (0..256 * 256).map(|k| cover.at((k % 256) * 128 + 64, (k / 256) * 128 + 64, 0)).collect();
    Pic { levels: vec![Level { w: 256, h: 256, points }], ..cover }
}
/// Another song begins under the saver: the player from that moment on
fn change(d: &mut Desk, kind: usize) -> Image {
    let mut view = View::new(FONTS.map(|n| asset(&format!("fonts/{n}.ftf"))).into()).unwrap();
    let mut demo = Demo::new();
    demo.cover = true;
    demo.settings[Setting::Saver as usize] = kind as i32 + 1;
    d.chip.set(Tex::COVER, cover(0));
    let mut film = Vec::new();
    for n in 0..70 * 60 + 25 {
        if n == 70 * 60 {
            let album = demo.now().album;
            while demo.now().album == album {
                demo.at += 1;
            }
            d.chip.set(Tex::COVER_OLD, cover(0));
            d.chip.set(Tex::COVER, cover(3));
        }
        let touch = (n < 3).then_some((160.0, 20.0));
        let input = Input { now: n * 1000 / 60, dt: 16 + (n % 3 > 0) as u32, touch, depth: 1.0, ..Input::default() };
        view.frame(&demo, &input, &mut vec![]);
        demo.pass(16);
        view.uploads().iter().for_each(|u| d.chip.upload(u));
        if [3, 8, 14, 24].contains(&(n as i32 - 70 * 60)) {
            film.push(d.chip.draw(&view.top, 400, 240, 0.0));
        }
    }
    Image::beside(&film, 4)
}

struct Desk {
    chip: Chip,
    letters: Type,
    list: List,
    model: Demo,
    dresses: Vec<Dress>,
    english: bool,
    time: f64,
}
impl Desk {
    fn new() -> Desk {
        let mut chip = Chip::new();
        let group = |g: u16| Group::parse(asset(&format!("{}.ftg", art::GROUPS[g as usize]))).unwrap();
        chip.load(art::SAVERS, &group(art::SAVERS));
        chip.load(art::CASSETTE, &group(art::CASSETTE));
        chip.set(Tex::COVER_OLD, cover(0));
        chip.set(Tex::COVER, cover(0));
        let mut letters = Type::new();
        let fonts = [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen];
        for (f, n) in fonts.into_iter().zip(FONTS) {
            letters.add(f, asset(&format!("fonts/{n}.ftf"))).unwrap();
        }
        let theme = |(number, _)| {
            let t = skin::theme(number);
            chip.load(t.group(), &group(t.group()));
            *t.dress()
        };
        let dresses = skin::offers().into_iter().map(theme).collect();
        let mut model = Demo::new();
        model.cover = true;
        Desk { chip, letters, list: List::default(), model, dresses, english: false, time: 0.0 }
    }
    fn step(&mut self, s: &mut Saver, dt: f32) -> bool {
        self.time += dt as f64;
        let m = Moment { model: &self.model, dt, time: self.time, tilt: (0.0, 0.0), depth: 1.0 };
        s.step(&m, (dt * 1000.0) as u32, &mut Vec::new())
    }
    fn draw(&mut self, s: &mut Saver, dress: usize) {
        let m = Moment { model: &self.model, dt: 0.0, time: self.time, tilt: (0.0, 0.0), depth: 1.0 };
        let words = if self.english { &ENGLISH } else { &KOREAN };
        self.list.clear(Rgba::BLACK);
        s.draw(&m, &self.dresses[dress % self.dresses.len()], words, &mut self.list, &mut self.letters);
        for u in self.letters.uploads() {
            self.chip.upload(&u);
        }
        let missing = self.chip.missing(&self.list);
        assert!(missing.is_empty(), "{missing:?}");
    }
    fn shot(&mut self, s: &mut Saver, dress: usize) -> Image {
        self.draw(s, dress);
        self.chip.draw(&self.list, 400, 240, 0.0)
    }
    /// Shown long enough to have come up fully
    fn ready(&mut self, kind: Kind) -> Saver {
        let mut s = Saver::new(kind);
        for _ in 0..40 {
            self.step(&mut s, 1.0 / 60.0);
        }
        s
    }
}
fn save(i: &Image, name: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shots/savers");
    std::fs::create_dir_all(&dir).unwrap();
    i.save_png(&dir.join(name).with_extension("png")).unwrap();
}

fn cut(i: &Image, x: usize, y: usize, w: usize, h: usize) -> Image {
    let rgb = (0..w * h).flat_map(|n| i.at(x + n % w, y + n / w)).collect();
    Image { w, h, rgb }
}
fn main() {
    let only = std::env::args().nth(1);
    let mut d = Desk::new();
    d.model.status.sleep = Some(30);
    for kind in Kind::ALL {
        let name = format!("{kind:?}").to_lowercase();
        if only.as_ref().is_some_and(|o| *o != name) {
            continue;
        }
        let mut s = d.ready(kind);
        let all: Vec<Image> = (0..d.dresses.len()).map(|i| d.shot(&mut s, i)).collect();
        println!("{name}: {:?}", d.chip.count(&d.list));
        save(&all[0].zoom(3), &name);
        let rows: Vec<Image> = all.chunks(2).map(|r| Image::beside(r, 6)).collect();
        save(&Image::below(&rows, 6).zoom(2), &format!("{name}-themes"));
        d.shot(&mut s, 0);
        save(&d.chip.pair(&d.list, 400, 240, 1.0).zoom(2), &format!("{name}-eyes"));
    }
    if only.as_ref().is_none_or(|o| o == "states") {
        // the longest names, no names and no cover, nothing in the player, another language and paused, a play of three hours
        let long = "두 번째 정거장에서 내리면 보이는 바다와 오래된 등대 이야기 (라이브 실황 완전판)";
        let demos = [0, 1, 2, 3, 4].map(|i| {
            let mut m = if i == 2 { Demo::empty() } else { Demo::new() };
            m.cover = matches!(i, 0 | 3 | 4);
            m.status.date = ft_base::Date { year: 2026, month: 11, day: 30, hour: 23, min: 58, sec: 41 };
            (m.status.sleep, m.status.language) = (Some([90, 12, 1, 45, 7][i]), if i == 3 { 2 } else { 1 });
            m.ms = [199_000, 0, 0, 30_000, 8_045_000][i];
            if i != 2 {
                let song = m.queue[m.at].song as usize;
                (0..2).filter(|_| i < 2).for_each(|_| {
                    m.songs[song].name = ["Night Bus — ", ""][i].to_string() + [long, "트랙 07"][i];
                    m.songs[song].artist = [long, ""][i].into();
                });
            }
            if i == 4 {
                let song = m.queue[m.at].song as usize;
                m.songs[song].name = "Мастер и Маргарита, 第三部 「夜の訪問者」".into();
                m.songs[song].artist = "Михаил Булгаков".into();
                m.songs[song].ms = 11_100_000;
            }
            if i == 3 {
                m.state = Playing::Paused;
            }
            m
        });
        for (n, demo) in demos.into_iter().enumerate() {
            (d.model, d.english) = (demo, n == 3);
            let shots: Vec<Image> = Kind::ALL
                .map(|k| {
                    let mut s = d.ready(k);
                    let shot = d.shot(&mut s, n);
                    println!("{k:?} {n}: {:?}", d.chip.count(&d.list));
                    shot
                })
                .into();
            let rows: Vec<Image> = shots.chunks(2).map(|r| Image::beside(r, 6)).collect();
            save(&Image::below(&rows, 6), &format!("states-{n}"));
        }
        (d.model, d.english) = (Demo::new(), false);
        d.model.cover = true;
    }
    if only.as_ref().is_none_or(|o| o == "night") {
        // young moon, no moon, dawn, a summer night, noon, another language
        let days = [
            (2026, 12, 14, 18, 40),
            (2026, 12, 8, 23, 0),
            (2026, 10, 3, 5, 30),
            (2026, 8, 12, 22, 30),
            (2026, 6, 2, 12, 0),
            (2026, 12, 18, 21, 0),
        ];
        let shots: Vec<Image> = days
            .into_iter()
            .enumerate()
            .map(|(i, (year, month, day, hour, min))| {
                d.model.status.date = ft_base::Date { year, month, day, hour, min, sec: 0 };
                d.english = i == 5;
                let mut s = d.ready(Kind::Night);
                d.shot(&mut s, i % 4)
            })
            .collect();
        let rows: Vec<Image> = shots.chunks(2).map(|r| Image::beside(r, 6)).collect();
        save(&Image::below(&rows, 6).zoom(2), "night-days");
        d.english = false;
        let mut s = d.ready(Kind::Night);
        let mut film = Vec::new();
        while film.len() < 12 {
            // to the first falling star: nothing else is new twice within a moment
            if d.step(&mut s, 0.5) || !film.is_empty() {
                while d.step(&mut s, 0.045) && film.len() < 12 {
                    film.push(d.shot(&mut s, 0));
                }
            }
        }
        let rows: Vec<Image> = film.chunks(4).map(|r| Image::beside(r, 4)).collect();
        save(&Image::below(&rows, 4), "night-star");
    }
    if only.as_ref().is_none_or(|o| o == "water") {
        // off, a few minutes, full, more than full, until the end of the song, without a song in English
        let states =
            [(None, false), (Some(4), false), (Some(90), false), (Some(240), false), (None, true), (Some(37), false)];
        let mut shots = Vec::new();
        for (i, (sleep, after)) in states.into_iter().enumerate() {
            (d.model.status.sleep, d.model.status.after_song) = (sleep, after);
            d.english = i >= 4;
            let mut s = d.ready(Kind::Water);
            shots.push(d.shot(&mut s, i % 4));
        }
        let rows: Vec<Image> = shots.chunks(2).map(|r| Image::beside(r, 6)).collect();
        save(&Image::below(&rows, 6).zoom(2), "water-states");
        d.english = false;
        (d.model.status.sleep, d.model.status.after_song) = (Some(30), false);
        let mut s = d.ready(Kind::Water);
        d.model.status.date.sec += 1;
        let film: Vec<Image> = (0..24)
            .map(|_| {
                d.step(&mut s, 1.0 / 30.0);
                cut(&d.shot(&mut s, 0), 82, 130, 100, 84).zoom(2)
            })
            .collect();
        let rows: Vec<Image> = film.chunks(8).map(|r| Image::beside(r, 4)).collect();
        save(&Image::below(&rows, 4), "water-film");
    }
    if only.as_ref().is_none_or(|o| o == "change") {
        // the player has letters of its own
        let mut desk = Desk::new();
        let all: Vec<Image> = (0..6).map(|k| change(&mut desk, k)).collect();
        save(&Image::below(&all, 4), "change");
    }
    if only.is_none_or(|o| o == "flap") {
        d.model.status.date.min = 59;
        let mut s = d.ready(Kind::Clock);
        d.model.status.date.hour += 1;
        d.model.status.date.min = 0;
        let mut film = Vec::new();
        for _ in 0..26 {
            d.step(&mut s, 1.0 / 60.0);
            film.push(d.shot(&mut s, 0));
        }
        let film: Vec<Image> = film.into_iter().step_by(2).take(12).collect();
        let rows: Vec<Image> = film.chunks(4).map(|r| Image::beside(r, 4)).collect();
        save(&Image::below(&rows, 4), "flap");
    }
}
