// SPDX-License-Identifier: GPL-3.0-only
//! A made-up desk for one page: hand, card, worker and camera. `mod common;` in an example of this crate, then
//! `common::looks("note", |s| { let mut d = s.page(ft_table::page::NOTE, Given::Nothing); … d.shot("empty"); })`.
//! The pictures go to `shots/<id>/<look>/<name>.png` and as sheets of eight to `shots/<id>/<look>-1.png`.
#![allow(dead_code)]
pub mod player;
pub mod samples;
use ft_base::{
    files::{Mem, Moody},
    Date, Res,
};
use ft_draw::{Font, Group, List, Tex, Type};
use ft_soft::{Chip, Image, Level, Pic};
use ft_text::marks;
use ft_view::{
    demo::Demo,
    scene::Moment,
    toy::{Toy, Want},
    work::{Bench, Go, Lens, Shot, Work},
    Input, Intent, Keys, Setting,
};
use std::path::{Path, PathBuf};

/// The big cover, which the app brings: a small one, twice as large
pub fn cover(chip: &mut Chip) {
    let small = Group::parse(std::fs::read(root().join("assets/demo.ftg")).unwrap()).unwrap();
    let from = Pic::read(&small.entries[0], small.bytes(&small.entries[0]));
    let points = (0..256 * 256).map(|i| from.at((i % 256) * 128 + 64, (i / 256) * 128 + 64, 0)).collect();
    chip.set(Tex::COVER, Pic { levels: vec![Level { w: 256, h: 256, points }], ..from });
}
/// Language, letters and hand of the settings
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub korean: bool,
    pub large: bool,
    pub left: bool,
}
impl Look {
    pub fn name(&self) -> String {
        let l = if self.korean { "ko" } else { ["en", "xx"][longest().is_some() as usize] };
        format!("{l}{}{}", if self.large { "-large" } else { "" }, if self.left { "-left" } else { "" })
    }
    pub fn wanted(&self, which: &str) -> bool {
        match longest() {
            Some(_) => !self.korean,
            None => which.is_empty() || self.name() == which,
        }
    }
}
/// The language with the longest words of all, for `tools/fits.sh`: `FT_XX` names its file. It takes the place of one whose nouns
/// have a single form. Nothing is painted then, and `shot` says which words lose their end.
pub fn longest() -> Option<i32> {
    static LONGEST: std::sync::OnceLock<Option<i32>> = std::sync::OnceLock::new();
    *LONGEST.get_or_init(|| language("FT_XX"))
}
/// The language in the place of English is one that is read from the right.
#[allow(dead_code)]
pub fn from_right() -> bool {
    other().is_some_and(|i| ft_text::tongue::ALL[i as usize - 1].from_right())
}
/// The language of the pictures in the place of English: `FT_LANG` names its file (`tools/words.py pack`)
pub fn other() -> Option<i32> {
    static OTHER: std::sync::OnceLock<Option<i32>> = std::sync::OnceLock::new();
    *OTHER.get_or_init(|| language("FT_LANG"))
}
/// The file that the variable names, `fr.ftw`: its number in the settings
fn language(variable: &str) -> Option<i32> {
    use ft_text::tongue;
    use ft_view::words::{self, Words};
    let path = std::path::PathBuf::from(std::env::var_os(variable)?);
    let code = path.file_stem().and_then(|s| s.to_str()).unwrap();
    let i = tongue::by_code(code).or(tongue::by_code("id")).unwrap();
    words::keep(Words::load(&tongue::ALL[i], &std::fs::read(&path).unwrap()).unwrap());
    Some(i as i32 + 1)
}
/// The four looks that have to be right: Korean, English with large letters, both hands
pub const LOOKS: [Look; 4] = [
    Look { korean: true, large: false, left: false },
    Look { korean: false, large: false, left: false },
    Look { korean: true, large: true, left: true },
    Look { korean: false, large: true, left: false },
];
/// The made-up card of `tools/desk/drawer.py`: forty things out of two years
pub fn two_years() -> Mem {
    fn put(card: &Mem, dir: &Path, name: &str) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let name = format!("{name}/{}", e.file_name().to_str().unwrap());
            match e.path().is_dir() {
                true => put(card, &e.path(), &name),
                false => card.put(&name, std::fs::read(e.path()).unwrap()),
            }
        }
    }
    let card = Mem::new();
    put(&card, &root().join("tools/desk/drawer"), "");
    card
}
/// Things as they seldom are: the longest names, a photo upright, a text without an end, a file and a picture that cannot be
/// read, voices with a song, with a name, and with neither
pub fn odd_things() -> Mem {
    let card = two_years();
    let from = |name: &str| std::fs::read(root().join("tools/desk/drawer/3ds/Fliptune/Drawer").join(name)).unwrap();
    // tools/fits.sh runs one example three times at once: each writes a file of its own
    let upright = root().join(format!("shots/upright-{}.png", std::process::id()));
    let (w, h) = (300, 400);
    let rgb = (0..w * h).flat_map(|i| match (i % w, i / w) {
        (x, y) if (x - 220) * (x - 220) + (y - 90) * (y - 90) < 1600 => [250, 226, 160],
        (x, y) if y > 260 + x / 6 => [86, 124, 92],
        (_, y) => [120 + y as u8 / 4, 160 + y as u8 / 5, 200],
    });
    let rgb = rgb.collect();
    std::fs::create_dir_all(root().join("shots")).unwrap();
    Image { w: w as usize, h: h as usize, rgb }.save_png(&upright).unwrap();
    let photo = std::fs::read(&upright).unwrap();
    std::fs::remove_file(&upright).unwrap();
    let voice = from("2026-09/0919-1414.wav");
    let long = "비 오는 날 정류장에서 한참 동안 들은 노래 (Live at the Olympic Hall, 2014 Remaster)";
    let band = "세상에서 가장 긴 이름을 가진 밴드와 친구들 feat. The Paper Umbrella Orchestra";
    let words = "세상에서제일긴낱말은띄어쓰기를하지않고계속해서이어서쓰는낱말입니다. Donaudampfschifffahrtsgesellschaftskapitaen, \
                 supercalifragilisticexpialidocious.\n\n"
        .repeat(4);
    let mut ini = String::from_utf8(from("2026-12/month.ini")).unwrap() + "\n";
    for (name, more, data) in [
        ("1225-1010.png", format!("kind=photo\ntitle={long}\nartist={band}\n"), photo),
        ("1224-1000.wav", "kind=voice\ntitle=여름 끝의 버스\nartist=오후네시\n".into(), voice.clone()),
        ("산책하다가 들은 아주 이상한 소리.wav", "kind=voice\ndate=2026-12-23 11:11\n".into(), voice),
        ("졸업 앨범과 그 밖의 아주 많은 것들.zip", "kind=file\ndate=2026-12-22 10:00\n".into(), vec![7; 64]),
        ("1221-0900.png", "kind=paint\n".into(), vec![7; 64]),
        ("1220-0900.txt", format!("kind=memo\ntitle={long}\nartist=W\n"), words.into_bytes()),
        ("1219-0900.png", "kind=sticky\ncolor=5\ntitle=비\nartist=\n".into(), from("2026-12/1220-0947.png")),
    ] {
        card.put(&format!("/3ds/Fliptune/Drawer/2026-12/{name}"), data);
        ini += &format!("[{name}]\n{more}\n");
    }
    card.put("/3ds/Fliptune/Drawer/2026-12/month.ini", ini.into_bytes());
    card
}
/// Goes through the states once for every look. The first word after `--` picks looks (`ko`), the second one pictures by the
/// beginning of their name.
pub fn looks(id: &str, walk: impl Fn(&Look, &dyn Fn(Box<dyn Toy>) -> Desk)) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (which, only) = (args.first().cloned().unwrap_or_default(), args.get(1).cloned().unwrap_or_default());
    for look in LOOKS.iter().filter(|l| l.wanted(&which)) {
        walk(look, &|page| Desk::new(id, *look, page, &only));
    }
}
/// The same with what somebody has made in two years, on Christmas of the second one
pub fn looks_with(id: &str, card: impl Fn() -> Mem, walk: impl Fn(&Look, &dyn Fn(Box<dyn Toy>) -> Desk)) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (which, only) = (args.first().cloned().unwrap_or_default(), args.get(1).cloned().unwrap_or_default());
    for look in LOOKS.iter().filter(|l| l.wanted(&which)) {
        walk(look, &|page| {
            let mut d = Desk::with(id, *look, page, &only, card());
            d.demo.status.date = Date { year: 2026, month: 12, day: 25, hour: 21, min: 14, sec: 0 };
            d
        });
    }
}
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn letters_of(font: &str) -> Vec<u8> {
    std::fs::read(root().join(format!("assets/fonts/{font}.ftf"))).unwrap()
}
const MORE: [(Font, &str); 4] =
    [(Font::Small, "more-small"), (Font::Body, "more-body"), (Font::Title, "more-title"), (Font::Pen, "more-pen")];
pub fn letters() -> Type {
    let mut letters = Type::new();
    let fonts = [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen];
    for (f, name) in fonts.into_iter().zip(["small", "body", "bold", "title", "pen"]) {
        letters.add(f, letters_of(name)).unwrap();
    }
    // names in the letters of the rest of the world
    for (f, name) in MORE {
        let data = letters_of(name);
        let head = Type::head(*data.first_chunk().unwrap()).unwrap();
        letters.add_more(f, &data[..head]).unwrap();
    }
    letters
}

/// A made-up film of 400 x 224 points: a lighthouse at the sea, and a ship that goes by
fn sea(x: f32, y: f32, s: f32) -> u16 {
    let wave = ((x * 0.05 + y * 0.9 + s * 2.0).sin() * (x * 0.013 - y * 0.3).cos()).max(0.0);
    let k = (y / 150.0).min(1.0);
    let mut c = [40.0 + 200.0 * k * k, 70.0 + 90.0 * k, 120.0 + 20.0 * k];
    if y > 150.0 {
        c = [30.0 + 60.0 * wave, 62.0 + 50.0 * wave, 84.0 + 40.0 * wave];
    }
    let ship = (s * 3.0) % 440.0 - 40.0;
    if (y > 143.0 && y < 152.0 && (x - ship).abs() < 26.0 - (y - 143.0) * 0.6)
        || (y > 132.0 && y <= 143.0 && (x - ship + 8.0).abs() < 7.0)
        || y > 165.0 + (300.0 - x).abs() * 0.4
        || (y > 66.0 && (x - 300.0).abs() < 5.0 + (y - 66.0) * 0.05)
    {
        c = [22.0, 26.0, 34.0];
    }
    let (dx, dy) = (x - 300.0, y - 62.0);
    if dx * dx + dy * dy < 40.0 || (dx < 0.0 && dy.abs() < -dx * 0.09) {
        c = [255.0, 236.0, 170.0];
    }
    let to = |v: f32, bits: u32| (v.clamp(0.0, 255.0) as u16) >> (8 - bits);
    to(c[0], 5) << 11 | to(c[1], 6) << 5 | to(c[2], 5)
}
/// The same picture out of a decoder, at another time for every film
struct Sea(Vec<[u8; 3]>, Option<u32>, [Vec<u8>; 3]);
impl Lens for Sea {
    fn open(&mut self, _: u32, _: u16, _: u16, _: &[u8]) -> Res<()> {
        Ok(())
    }
    fn send(&mut self, data: &[u8]) -> Res<()> {
        self.1 = data.get(6).map(|&n| n as u32 / 2 + data.len() as u32);
        Ok(())
    }
    fn next(&mut self) -> Res<Option<Shot>> {
        let Some(n) = self.1.take() else { return Ok(None) };
        let point = |x: usize, y: usize| {
            let c = sea(x as f32 * 400.0 / 320.0, y as f32, n as f32);
            [(c >> 11) as f32 * 8.2, (c >> 5 & 63) as f32 * 4.05, (c & 31) as f32 * 8.2]
        };
        let yuv = |[r, g, b]: [f32; 3]| {
            let y = 0.299 * r + 0.587 * g + 0.114 * b;
            [y as u8, (128.0 + 0.564 * (b - y)) as u8, (128.0 + 0.713 * (r - y)) as u8]
        };
        self.0 = (0..320 * 240).map(|i| yuv(point(i % 320, i / 320))).collect();
        self.2 = [0, 1, 2].map(|p| {
            let step = 1 + (p > 0) as usize;
            let rows = (0..240).step_by(step).flat_map(|y| (0..320).step_by(step).map(move |x| y * 320 + x));
            rows.map(|i| self.0[i][p]).collect()
        });
        Ok(Some(Shot { w: 320, h: 240, full: true, bt709: false }))
    }
    fn row(&self, plane: usize, y: usize) -> &[u8] {
        let wide = 320 >> (plane > 0) as usize;
        &self.2[plane][y * wide..][..wide]
    }
    fn flush(&mut self) {
        self.1 = None;
    }
}
pub struct Desk {
    pub page: Box<dyn Toy>,
    pub demo: Demo,
    pub card: std::sync::Arc<Mem>,
    pub now: u64,
    pub tilt: (f32, f32),
    pub pad: (f32, f32),
    pub depth: f32,
    /// Everything the page has ordered, except work (done by the desk) and sounds (counted)
    pub out: Vec<Intent>,
    pub sounds: usize,
    /// What the page wanted to have opened last
    pub want: Option<Want>,
    /// Frames in which `step` said that something had changed
    pub drawn: usize,
    /// The card may be read and written; milliseconds that it takes for one step
    pub may: (bool, bool),
    /// The card is out of its slot
    pub pulled: bool,
    /// Which calls the card refuses: `|c| c == "write"` is a full one
    pub refuses: fn(&str) -> bool,
    work: Vec<(Work, u64)>,
    chip: Chip,
    letters: Type,
    dir: PathBuf,
    look: Look,
    only: String,
    guide: Option<PathBuf>,
    shots: Vec<Image>,
    /// Triangles and orders of the dearest picture
    pub most: [u32; 2],
    /// Microseconds spent in `step`, and in `top` and `bottom`, on this PC
    pub took: [u32; 2],
}
fn load(chip: &mut Chip, g: u16) {
    let file = ft_table::art::name(g).and_then(|n| std::fs::read(root().join(format!("assets/{n}.ftg"))).ok());
    if let Some(f) = file {
        chip.load(g, &Group::parse(f).unwrap());
    }
}
impl Desk {
    pub fn new(id: &str, look: Look, page: Box<dyn Toy>, only: &str) -> Desk {
        Desk::with(id, look, page, only, Mem::new())
    }
    pub fn with(id: &str, look: Look, page: Box<dyn Toy>, only: &str, card: Mem) -> Desk {
        let mut demo = Demo::new();
        demo.status.wide = std::env::var_os("FT_WIDE").is_some();
        demo.settings[Setting::Wide as usize] = demo.status.wide as i32;
        demo.status.language = if look.korean { 1 } else { longest().or(other()).unwrap_or(2) };
        for (s, v) in [
            (Setting::Language, demo.status.language),
            (Setting::Letters, look.large as i32),
            (Setting::LeftHand, look.left as i32),
        ] {
            demo.settings[s as usize] = v;
        }
        if !look.korean && longest().is_none() {
            let song = ft_view::Model::now(&demo).id as usize;
            demo.songs[song].name = "The Last Bus of Summer".into();
            demo.songs[song].artist = "Paper Umbrella".into();
        }
        let mut chip = Chip::new();
        // the covers of the made-up songs are pictures of their own
        [page.group(), ft_view::art::DEMO].iter().chain(page.also()).for_each(|&g| load(&mut chip, g));
        cover(&mut chip);
        let guide = std::env::var_os("FT_GUIDE_SHOT").map(PathBuf::from);
        let mut d = Desk {
            page,
            demo,
            card: card.into(),
            now: 1000,
            tilt: (0.0, 0.0),
            pad: (0.0, 0.0),
            depth: 1.0,
            out: vec![],
            sounds: 0,
            want: None,
            drawn: 0,
            may: (true, true),
            pulled: false,
            refuses: |_| false,
            work: vec![],
            chip,
            letters: letters(),
            dir: root().join("shots").join(id),
            look,
            only: guide.as_deref().and_then(Path::file_stem).and_then(|s| s.to_str()).unwrap_or(only).into(),
            guide,
            shots: vec![],
            most: [0; 2],
            took: [0; 2],
        };
        d.wait(100);
        d
    }
    /// One frame of 16 ms
    pub fn frame(&mut self, touch: Option<(f32, f32)>, keys: Keys) -> bool {
        self.now += 16;
        let i = Input {
            now: self.now,
            dt: 16,
            keys,
            touch,
            tilt: self.tilt,
            pad: self.pad,
            depth: self.depth,
            ..Input::default()
        };
        let mut out = vec![];
        let m =
            Moment { model: &self.demo, dt: 0.016, time: self.now as f64 / 1000.0, tilt: self.tilt, depth: self.depth };
        let begin = std::time::Instant::now();
        let had = self.page.also();
        let on = self.page.step(&m, &i, &mut out);
        let news = self.page.also().iter().filter(|g| !had.contains(g));
        news.for_each(|&g| load(&mut self.chip, g));
        self.took[0] += begin.elapsed().as_micros() as u32;
        self.demo.pass(16);
        self.take(out);
        self.want = self.page.wants().or(self.want.take());
        self.drawn += on as usize;
        // while words are measured eight pictures a second are enough for what a page learns from drawing
        if on && (longest().is_none() || self.now % 128 < 16) {
            self.lists();
        }
        (0..4).for_each(|_| self.job());
        on
    }
    fn take(&mut self, out: Vec<Intent>) {
        for o in out {
            match o {
                Intent::Work(w) => self.work.push((w, 0)),
                Intent::Sound(..) => self.sounds += 1,
                Intent::Keep(page, what) => self.demo.kept.push((page, what)),
                o => {
                    self.demo.obey(&o);
                    self.out.push(o);
                }
            }
        }
    }
    /// One step of the worker, which gets through about four of them between two pictures
    fn job(&mut self) {
        let today = Date { year: 2025, month: 12, day: 25, ..Date::default() };
        let Some(i) = self.work.iter().position(|w| w.1 <= self.now) else { return };
        let (w, _) = self.work.remove(i);
        let (pulled, refuses) = (self.pulled, self.refuses);
        let card = Moody { card: &*self.card, fails: |call: &str, _: &str| pulled || refuses(call) };
        let lens = || Some(Box::new(Sea(vec![], None, Default::default())) as Box<dyn Lens>);
        match w.step(&Bench::new(&card, self.may, today, self.now as u32, false).lending(&lens)) {
            Go::On => self.work.push((w, 0)),
            Go::Wait(ms) => self.work.push((w, self.now + ms as u64)),
            Go::Over => {}
        }
    }
    /// A camera preview supplied by a page example, in the same order as Shot::Grey.
    pub fn camera(&mut self, grey: &[u8]) {
        let points = grey.iter().map(|&c| [c, c, c, 255]).collect();
        self.chip.set(Tex::EYE, Pic { levels: vec![Level { w: 400, h: 240, points }], smooth: true, ..Pic::default() });
    }
    /// The same in colour, as the camera looks through
    pub fn colours(&mut self, rgb: &[[u8; 3]]) {
        let points = rgb.iter().map(|&[r, g, b]| [r, g, b, 255]).collect();
        self.chip.set(Tex::EYE, Pic { levels: vec![Level { w: 400, h: 240, points }], smooth: true, ..Pic::default() });
    }
    pub fn busy(&self) -> usize {
        self.work.len()
    }
    fn lists(&mut self) -> [List; 2] {
        if let Some(ms) = self.demo.film.as_ref().filter(|f| f.0.seen).map(|f| f.0.ms) {
            let tiles = ft_draw::tiled(512, 256, |x, y| sea(x as f32, y as f32, ms as f32 / 1000.0));
            for what in [
                ft_draw::Fill::Make { w: 512, h: 256, clear: false, smooth: true },
                ft_draw::Fill::Part { x: 0, y: 0, w: 512, h: 256, tiles: tiles.into() },
            ] {
                self.chip.upload(&ft_draw::Upload { tex: ft_draw::Tex::FILM, what });
            }
        }
        let mut l = <[List; 2]>::default();
        let m =
            Moment { model: &self.demo, dt: 0.0, time: self.now as f64 / 1000.0, tilt: self.tilt, depth: self.depth };
        let begin = std::time::Instant::now();
        self.page.top(&m, &mut l[0], &mut self.letters);
        self.page.bottom(&m, &mut l[1], &mut self.letters);
        self.took[1] += begin.elapsed().as_micros() as u32;
        // what a name needs of the second files comes at once here
        for _ in 0..32 {
            let wants = self.letters.wants();
            if wants.is_empty() {
                break;
            }
            for n in wants {
                let name = if n.is_batang() { "batang" } else { MORE.iter().find(|m| m.0 == n.font).unwrap().1 };
                let mut f = std::fs::File::open(root().join(format!("assets/fonts/{name}.ftf"))).unwrap();
                use std::io::{Read, Seek, SeekFrom};
                f.seek(SeekFrom::Start(n.at.into())).unwrap();
                let mut bytes = vec![0; n.len as usize];
                f.read_exact(&mut bytes).unwrap();
                self.letters.give(n, bytes);
            }
            l = <[List; 2]>::default();
            self.page.top(&m, &mut l[0], &mut self.letters);
            self.page.bottom(&m, &mut l[1], &mut self.letters);
        }
        let mut up = self.letters.uploads();
        self.page.uploads(&mut up);
        up.iter().for_each(|u| self.chip.upload(u));
        // Counting repaints both screens on every frame. The guide needs the uploads but no performance figures.
        if self.guide.is_some() {
            return l;
        }
        for l in &l {
            let n = self.chip.count(l);
            self.most = [self.most[0].max(n.triangles), self.most[1].max(n.orders)];
        }
        l
    }
    pub fn wait(&mut self, ms: u32) {
        (0..ms.div_ceil(16)).for_each(|_| _ = self.frame(None, Keys(0)));
    }
    pub fn hold(&mut self, x: f32, y: f32, ms: u32) {
        (0..ms.div_ceil(16)).for_each(|_| _ = self.frame(Some((x, y)), Keys(0)));
    }
    pub fn tap(&mut self, x: f32, y: f32) {
        self.hold(x, y, 50);
        self.wait(200);
    }
    /// The pen goes along these places, `ms` from one to the next, and leaves the glass.
    pub fn stroke(&mut self, way: &[(f32, f32)], ms: u32) {
        for w in way.windows(2) {
            let n = ms.div_ceil(16);
            for i in 0..n {
                let k = i as f32 / n as f32;
                self.frame(Some((w[0].0 + (w[1].0 - w[0].0) * k, w[0].1 + (w[1].1 - w[0].1) * k)), Keys(0));
            }
        }
        if let Some(&w) = way.last() {
            self.frame(Some(w), Keys(0));
        }
        self.wait(32);
    }
    pub fn press(&mut self, k: Keys) {
        (0..3).for_each(|_| _ = self.frame(None, k));
        self.wait(32);
    }
    pub fn image(&mut self) -> Image {
        let l = self.lists();
        for l in &l {
            assert_eq!(self.chip.missing(l), [], "a picture that is in no loaded group (`Toy::also`) or not uploaded");
        }
        let top = if l[0].wide {
            let n = self.chip.count(&l[0]);
            println!("wide: {} orders, {} triangles, {} logical points", n.orders, n.triangles, n.points);
            self.chip.wide(&l[0])
        } else {
            self.chip.draw(&l[0], 400, 240, 0.0)
        };
        let low = self.chip.draw(&l[1], 320, 240, 0.0);
        Image::below(&[top, low], 0)
    }
    /// Both eyes of the upper screen side by side
    pub fn eyes(&mut self, name: &str) {
        if name.starts_with(&self.only) && longest().is_none() {
            let l = self.lists();
            let both = [-1.0, 1.0].map(|e| self.chip.draw(&l[0], 400, 240, e));
            std::fs::create_dir_all(&self.dir).unwrap();
            Image::beside(&both, 6).save_png(&self.dir.join(format!("{}-{name}.png", self.look.name()))).unwrap();
        }
    }
    pub fn shot(&mut self, name: &str) {
        // tools/guide.sh wants one frame from the example, without the rest of the tour or the contact sheets.
        if let Some(path) = self.guide.clone() {
            if name == self.only {
                self.image().save_png(&path).unwrap();
                std::process::exit(0);
            }
            return;
        }
        if longest().is_some() {
            return self.lost(name);
        }
        if name.starts_with(&self.only) {
            let i = self.image();
            let dir = self.dir.join(self.look.name());
            std::fs::create_dir_all(&dir).unwrap();
            i.save_png(&dir.join(format!("{name}.png"))).unwrap();
            self.shots.push(i);
        }
    }
    /// Words cut since the last time, and those that lie across an edge at this moment
    fn lost(&mut self, name: &str) {
        let mut all = marks::take();
        all.retain(|l| l.2 == "cut");
        self.lists();
        all.extend(marks::take());
        let page = self.dir.file_name().unwrap().to_str().unwrap();
        for (text, points, how) in all {
            println!("lost\t{page}\t{name}\t{}\t{points}\t{how}\t{text}", self.look.name());
        }
    }
    /// `n` pictures of one movement side by side, `every` ms from one to the next
    pub fn strip(&mut self, name: &str, n: usize, every: u32) {
        if !name.starts_with(&self.only) || longest().is_some() {
            return self.wait(n as u32 * every);
        }
        let mut all = vec![];
        for _ in 0..n {
            all.push(self.image());
            self.wait(every);
        }
        std::fs::create_dir_all(&self.dir).unwrap();
        Image::beside(&all, 4).save_png(&self.dir.join(format!("{}-{name}.png", self.look.name()))).unwrap();
    }
}
impl Drop for Desk {
    /// Writes the sheets and says what the most expensive picture has cost.
    fn drop(&mut self) {
        if std::thread::panicking() || self.shots.is_empty() {
            return;
        }
        for (i, some) in self.shots.chunks(8).enumerate() {
            let rows: Vec<Image> = some.chunks(4).map(|r| Image::beside(r, 6)).collect();
            Image::below(&rows, 6).save_png(&self.dir.join(format!("{}-{}.png", self.look.name(), i + 1))).unwrap();
        }
        println!(
            "{}: {} pictures, at most {} triangles, {} orders",
            self.look.name(),
            self.shots.len(),
            self.most[0],
            self.most[1]
        );
    }
}
