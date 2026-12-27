// SPDX-License-Identifier: MIT
//! Pictures of the cassette and its drawer in all their states, as shots/cassette/*.png.
//!     cargo run --release -p ft-view --example cassette [name]
use ft_draw::{Font, Group, List, Mat, Rgba, Type};
use ft_soft::{Chip, Image};
use ft_view::{
    art,
    demo::Demo,
    model::Playing,
    scene::Moment,
    toy::{
        body::{self, Body, Eye, Writing},
        cassette::Cassette,
        drawer::Drawer,
        tape::Tape,
        Chest, Toy,
    },
    Input, Intent, Keys,
};
use std::path::{Path, PathBuf};

/// The console of the mock-ups speaks Korean
fn demo() -> Demo {
    let mut d = Demo::new();
    d.status.language = 1;
    d
}
struct Desk {
    chip: Chip,
    letters: Type,
    out: PathBuf,
    only: Option<String>,
    lists: [List; 2],
    now: u64,
    demo: Demo,
}
impl Desk {
    fn new() -> Desk {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut chip = Chip::new();
        let file = std::fs::read(root.join("assets/cassette.ftg")).unwrap();
        chip.load(art::CASSETTE, &Group::parse(file).unwrap());
        let mut letters = Type::new();
        for (f, name) in [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen]
            .into_iter()
            .zip(["small", "body", "bold", "title", "pen"])
        {
            letters.add(f, std::fs::read(root.join(format!("assets/fonts/{name}.ftf"))).unwrap()).unwrap();
        }
        let out = root.join("shots/cassette");
        std::fs::create_dir_all(&out).unwrap();
        let only = std::env::args().nth(1);
        Desk { chip, letters, out, only, lists: Default::default(), now: 1000, demo: demo() }
    }
    fn wants(&self, name: &str) -> bool {
        self.only.as_deref().is_none_or(|o| name.starts_with(o))
    }
    fn save(&self, name: &str, i: &Image) {
        i.save_png(&self.out.join(format!("{name}.png"))).unwrap();
    }
    fn draw(&mut self, l: &List, w: usize, eye: f32) -> Image {
        self.letters.uploads().iter().for_each(|u| self.chip.upload(u));
        assert_eq!(self.chip.missing(l), []);
        self.chip.draw(l, w, 240, eye)
    }
    /// `frames` pictures of 1/60 s with the same hand
    fn go(&mut self, toy: &mut dyn Toy, i: Input, frames: u32) -> Vec<Intent> {
        let mut out = Vec::new();
        for _ in 0..frames {
            self.now += if self.now % 3 == 0 { 16 } else { 17 };
            if self.demo.state == Playing::Yes {
                self.demo.ms += 1000 / 60;
            }
            let m = Moment { model: &self.demo, dt: 1.0 / 60.0, time: 0.0, tilt: i.tilt, depth: i.depth };
            toy.step(&m, &Input { now: self.now, dt: 16, ..i }, &mut out);
        }
        for o in &out {
            match o {
                Intent::Seek(ms) => self.demo.ms = *ms,
                Intent::Toggle if self.demo.state == Playing::Yes => self.demo.state = Playing::Paused,
                Intent::Toggle => self.demo.state = Playing::Yes,
                _ => {}
            }
        }
        out
    }
    /// Upper and lower screen, as the mock-ups show them
    fn both(&mut self, toy: &mut dyn Toy, eye: f32) -> [Image; 2] {
        self.letters.begin();
        let mut lists = std::mem::take(&mut self.lists);
        let m = Moment { model: &self.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        toy.top(&m, &mut lists[0], &mut self.letters);
        toy.bottom(&m, &mut lists[1], &mut self.letters);
        let r = [self.draw(&lists[0], 400, eye), self.draw(&lists[1], 320, 0.0)];
        self.lists = lists;
        r
    }
    /// The drawer page without the tabs of a theme
    fn drawer(&mut self, w: &mut Drawer, i: Input, frames: u32, eye: f32) -> ([Image; 2], Option<u8>) {
        let mut taken = None;
        for _ in 0..frames {
            self.now += 17;
            let m = Moment { model: &self.demo, dt: 1.0 / 60.0, time: 0.0, tilt: i.tilt, depth: i.depth };
            let (_, t) = w.step(&m, &Input { now: self.now, dt: 17, ..i }, &mut Vec::new());
            taken = taken.or(t.map(|t| t.0));
        }
        self.letters.begin();
        let mut lists = std::mem::take(&mut self.lists);
        let m = Moment { model: &self.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        w.top(&m, &mut lists[0], &mut self.letters);
        w.bottom(&m, &mut lists[1], &mut self.letters);
        w.over(&m, &mut lists[1], &mut self.letters);
        let r = [self.draw(&lists[0], 400, eye), self.draw(&lists[1], 320, 0.0)];
        self.lists = lists;
        (r, taken)
    }
    fn shot(&mut self, name: &str, toy: &mut dyn Toy) {
        let i = self.both(toy, 0.0);
        self.save(name, &Image::below(&i, 10));
    }
}
/// A finger that goes round a hub: `a` in radians, counter-clockwise from the right
fn round(hub: usize, a: f32) -> Input {
    let (x, y) = (160.0 + body::HUBS[hub].0 * 29.0, 105.0 - body::HUBS[hub].1 * 29.0);
    Input { touch: Some((x + 34.0 * a.cos(), y - 34.0 * a.sin())), ..Input::default() }
}

fn main() {
    let mut d = Desk::new();
    let rest = Input::default();
    if d.wants("still") {
        let mut c = Cassette::new();
        d.go(&mut c, rest, 60);
        d.shot("still", &mut c);
        for (l, name) in d.lists.iter().zip(["upper", "lower"]) {
            println!("{name}: {:?}, {} letters and flat corners", d.chip.count(l), l.verts.len());
        }
        let eyes = [-1.0, 1.0].map(|e| d.both(&mut c, e)[0].clone());
        d.save("still-eyes", &Image::beside(&eyes, 6));
        ft_soft::save_moving(&d.out.join("still-depth.png"), &eyes, 180).unwrap();
    }
    if d.wants("wind") {
        let mut c = Cassette::new();
        d.go(&mut c, rest, 30);
        d.go(&mut c, round(1, 0.6), 2);
        for k in 0..60 * 8 {
            d.go(&mut c, round(1, 0.6 + k as f32 * 0.118), 1);
        }
        d.shot("wind", &mut c);
        let mut row = Vec::new();
        for k in 0..8 {
            for f in 0..6 {
                d.go(&mut c, round(1, 0.9 + (k * 6 + f) as f32 * 0.118), 1);
            }
            row.push(Image::below(&d.both(&mut c, 0.0), 4));
        }
        d.save("wind-film", &Image::below(&[Image::beside(&row[..4], 4), Image::beside(&row[4..], 4)], 6));
        d.go(&mut c, rest, 20);
        d.shot("wind-let-go", &mut c);
        // the other hub, against the clock
        d.go(&mut c, round(0, 2.0), 6);
        d.shot("wind-hop", &mut c);
        for k in 0..100 {
            d.go(&mut c, round(0, 2.0 - k as f32 * 0.11), 1);
        }
        d.shot("wind-left", &mut c);
    }
    if d.wants("parts") {
        let mut c = Cassette::new();
        d.go(&mut c, rest, 30);
        let at = |x: f32, y: f32| Input { touch: Some((160.0 + x * 29.0, 105.0 - y * 29.0)), ..Input::default() };
        d.go(&mut c, at(body::STAR.0, body::STAR.1), 16);
        d.shot("parts-star", &mut c);
        d.go(&mut c, rest, 60);
        d.go(&mut c, at(body::SCREWS[1].0, body::SCREWS[1].1), 4);
        d.shot("parts-screw", &mut c);
        d.go(&mut c, rest, 60);
        d.go(&mut c, at(body::TABS[0].0, body::TABS[0].1), 4);
        d.shot("parts-tab", &mut c);
        d.go(&mut c, rest, 60);
        d.go(&mut c, at(0.2, -3.1), 4);
        d.shot("parts-felt", &mut c);
        d.go(&mut c, rest, 60);
        for k in 0..12 {
            d.go(&mut c, at(0.5 + k as f32 * 0.12, 2.0 - k as f32 * 0.08), 1);
        }
        d.shot("parts-push", &mut c);
        d.go(&mut c, Input { keys: Keys::A, ..rest }, 1);
        d.go(&mut c, rest, 60);
        d.shot("parts-pause", &mut c);
    }
    if d.wants("titles") {
        for (k, title) in [
            "밤",
            "아무도 없는 운동장에서 혼자 부르던 노래를 이제는 네가 불러 주었으면 (어쿠스틱)",
            "Somewhere Between the Last Train and the First Light of Sunday Morning (Live at the Harbor)",
            "그날 우리가 놓친 버스는 어디로 갔을까",
            "Donaudampfschifffahrtselektrizitätenhauptbetriebswerkbauunterbeamtengesellschaft",
            "夏の終わりのバス停",
        ]
        .into_iter()
        .enumerate()
        {
            let song = d.demo.queue[d.demo.at].song as usize;
            d.demo.songs[song].name = title.into();
            let mut c = Cassette::new();
            d.go(&mut c, rest, 60);
            d.shot(&format!("titles-{k}"), &mut c);
        }
        d.demo = demo();
        d.demo.state = Playing::Nothing;
        let mut c = Cassette::new();
        d.go(&mut c, rest, 60);
        d.shot("titles-none", &mut c);
        d.demo = demo();
    }
    if d.wants("bar") {
        // pressed, in English, a radio play of three hours, without a song
        let mut row = Vec::new();
        let press = |x: f32| Input { touch: Some((x, 222.0)), ..Input::default() };
        for (korean, playing, hand) in
            [(true, true, press(30.0)), (false, false, press(300.0)), (false, true, rest), (true, false, rest)]
        {
            d.demo.status.language = if korean { 1 } else { 2 };
            d.demo.state = if playing { Playing::Yes } else { Playing::Paused };
            let long = playing && !korean;
            let song = d.demo.queue[d.demo.at].song as usize;
            if long {
                (d.demo.songs[song].ms, d.demo.ms) = (11_525_000, 3_725_000);
                d.demo.songs[song].name = "The Lighthouse Keeper, Parts 1 to 12".into();
            }
            if korean && !playing {
                d.demo.state = Playing::Nothing;
            }
            let mut c = Cassette::new();
            d.go(&mut c, rest, 30);
            d.go(&mut c, hand, 6);
            for k in 0..if long { 400 } else { 0 } {
                d.go(&mut c, round(1, 0.6 + k as f32 * 0.118), 1);
            }
            row.push(d.both(&mut c, 0.0)[1].clone());
            d.demo = demo();
        }
        d.save("bar", &Image::below(&[Image::beside(&row[..2], 4), Image::beside(&row[2..], 4)], 4));
    }
    if d.wants("round") {
        // from six sides, without the mat
        let tape = Tape::new(3, 200_000);
        let w = Writing::new(&d.demo, &d.letters, &tape);
        let b = Body::still(&tape, 72_000.0);
        let mut row = Vec::new();
        for (x, y, z) in [
            (0.0, 0.0, 0.0),
            (-0.6, 0.0, 0.2),
            (-1.35, 0.25, 0.0),
            (0.9, 0.5, 0.0),
            (0.0, std::f32::consts::PI, 0.0),
            (-0.5, 1.2, 0.0),
        ] {
            let mut l = List::default();
            l.clear(Rgba::hex(0x8FA5A0));
            d.letters.begin();
            let view = Mat::moved(0.0, 0.0, -26.0) * Mat::turn_x(x) * Mat::turn_y(y) * Mat::turn_z(z);
            let eye = Eye::new(view, 26.0 * 27.0, 400.0, 26.0, 0.0);
            l.camera(eye.cam);
            b.draw(&eye, &Mat::ONE, [&w; 2], &mut l, &mut d.letters);
            row.push(d.draw(&l, 400, 0.0));
        }
        d.save("round", &Image::below(&[Image::beside(&row[..3], 4), Image::beside(&row[3..], 4)], 4));
    }
    if d.wants("drawer") {
        let mut w = Drawer::new();
        let (p, _) = d.drawer(&mut w, rest, 2, 0.0);
        d.save("drawer", &Image::below(&p, 10));
        for (l, name) in d.lists.iter().zip(["upper", "lower"]) {
            println!("drawer, {name}: {:?}", d.chip.count(l));
        }
        let eyes = [-1.0, 1.0].map(|e| d.drawer(&mut w, rest, 1, e).0[0].clone());
        ft_soft::save_moving(&d.out.join("drawer-depth.png"), &eyes, 180).unwrap();
        d.drawer(&mut w, Input { touch: Some((150.0, 110.0)), ..rest }, 6, 0.0);
        let mut row = Vec::new();
        for _ in 0..8 {
            row.push(Image::below(&d.drawer(&mut w, rest, 2, 0.0).0, 4));
        }
        for f in d.lists.iter() {
            println!("on its way: {:?}", d.chip.count(f));
        }
        d.save("drawer-out", &Image::below(&[Image::beside(&row[..4], 4), Image::beside(&row[4..], 4)], 6));
        w.put(0);
        let mut row = Vec::new();
        for _ in 0..8 {
            row.push(Image::below(&d.drawer(&mut w, rest, 2, 0.0).0, 4));
        }
        d.save("drawer-back", &Image::below(&[Image::beside(&row[..4], 4), Image::beside(&row[4..], 4)], 6));
    }
    if d.wants("tilt") {
        let mut c = Cassette::new();
        let mut row = Vec::new();
        for x in [-0.8, 0.0, 0.8] {
            d.go(&mut c, Input { tilt: (x, 0.0), ..rest }, 90);
            row.push(d.both(&mut c, 0.0)[0].clone());
        }
        for y in [-0.8, 0.0, 0.8] {
            d.go(&mut c, Input { tilt: (0.0, y), ..rest }, 90);
            row.push(d.both(&mut c, 0.0)[0].clone());
        }
        d.save("tilt", &Image::below(&[Image::beside(&row[..3], 4), Image::beside(&row[3..], 4)], 4));
    }
}
