// SPDX-License-Identifier: MIT
//! Pictures of the record boxes for looking at: `shots/crates/`. Single ones, both eyes, and films as rows of pictures.
//!
//!     cargo run -q --release -p ft-view --example crates [part of a name [shop|lagoon|book]]
//!
//! With a theme the boxes wear its dress, and its name is in front of the file's.
use ft_draw::{Font, Group, List, Nine, Rgba, Sprite, Tex, Type};
use ft_soft::{Chip, Image};
use ft_view::{
    art,
    demo::Demo,
    model::Setting,
    scene::{
        book::Book,
        crates::{Crates, Dress},
        lagoon::Lagoon,
        shop::Shop,
        Moment,
    },
    skin::Theme,
};
use std::path::PathBuf;

const PAGE: Tex = Tex::asset(art::DEMO, 26);
const fn page(x: u16, y: u16, w: u16, h: u16) -> Sprite {
    Sprite { tex: PAGE, x, y, w, h, scale: 1 }
}
/// Plain wood, from `art/demo/stand.py`
const DRESS: Dress = Dress {
    room: Sprite { tex: Tex::asset(art::DEMO, 24), x: 0, y: 0, w: 412, h: 240, scale: 1 },
    room_z: 11.0,
    ground: 120.0,
    crate_mesh: Tex::asset(art::DEMO, 27),
    crate_tex: Tex::asset(art::DEMO, 25),
    crate_glass: false,
    edge: Rgba::hex(0xE6DCC4),
    shadow: page(128, 0, 64, 64),
    label: Nine { sprite: page(0, 0, 64, 56), edge: [8, 8, 10, 10], repeat: false },
    tag: Nine { sprite: page(72, 0, 24, 24), edge: [6, 6, 8, 8], repeat: false },
    ink: Rgba::hex(0x2C2422),
    note: Rgba::hex(0x96543C),
    rule: Rgba::hex(0xD6C4A0),
};

struct Desk {
    chip: Chip,
    letters: Type,
    list: List,
    crates: Crates,
    demo: Demo,
    dress: Dress,
    time: f64,
    /// Seconds since the picture before
    dt: f32,
    /// Points filled, orders, triangles of the dearest picture so far
    most: [u32; 3],
}
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
impl Desk {
    fn new(demo: Demo, album: u32) -> Desk {
        let mut chip = Chip::new();
        for g in [art::CRATES, art::DEMO] {
            let f = root().join("assets").join(format!("{}.ftg", art::GROUPS[g as usize]));
            chip.load(g, &Group::parse(std::fs::read(&f).unwrap()).unwrap());
        }
        let mut letters = Type::new();
        for (f, name) in [
            (Font::Small, "small"),
            (Font::Body, "body"),
            (Font::Bold, "bold"),
            (Font::Title, "title"),
            (Font::Pen, "pen"),
        ] {
            letters.add(f, std::fs::read(root().join(format!("assets/fonts/{name}.ftf"))).unwrap()).unwrap();
        }
        let mut d = Desk {
            chip,
            letters,
            list: List::default(),
            crates: Crates::new(),
            demo,
            dress: DRESS,
            time: 0.0,
            dt: 0.0,
            most: [0; 3],
        };
        let named = std::env::args().nth(2);
        if let Some(theme) = named.and_then(|n| themes().into_iter().find(|t| t.name()[1].to_lowercase().contains(&n)))
        {
            d.wear(&*theme);
        }
        d.step(0.0, |_, _| ());
        d.fly(album);
        d
    }
    /// Goes to this album and waits until all is still.
    fn fly(&mut self, album: u32) {
        self.crates.go(album);
        while self.step(1.0 / 60.0, |_, _| ()) | self.list() {}
    }
    fn wear(&mut self, theme: &dyn Theme) {
        let file = root().join("assets").join(format!("{}.ftg", art::GROUPS[theme.group() as usize]));
        self.chip.load(theme.group(), &Group::parse(std::fs::read(&file).unwrap()).unwrap());
        self.dress = *theme.dress();
    }
    fn step(&mut self, dt: f32, f: impl FnOnce(&mut Crates, &Moment)) -> bool {
        (self.time, self.dt) = (self.time + dt as f64, dt);
        let m = Moment { model: &self.demo, dt, time: self.time, tilt: (0.0, 0.0), depth: 1.0 };
        f(&mut self.crates, &m);
        self.crates.step(&m).1
    }
    /// The picture after a step. True: it is not still yet.
    fn list(&mut self) -> bool {
        let m = Moment { model: &self.demo, dt: self.dt, time: self.time, tilt: (0.0, 0.0), depth: 1.0 };
        self.letters.begin();
        self.list.clear(Rgba::BLACK);
        let again = self.crates.draw(&m, &self.dress, &mut self.list, &mut self.letters);
        self.sent();
        self.dt = 0.0;
        again
    }
    fn one(&mut self, album: Option<u32>, name: &str, note: &str) -> Image {
        self.time += 1.0 / 60.0;
        let m = Moment { model: &self.demo, dt: 1.0 / 60.0, time: self.time, tilt: (0.0, 0.0), depth: 1.0 };
        self.letters.begin();
        self.list.clear(Rgba::BLACK);
        self.crates.draw_one(&m, &self.dress, album, None, name, note, &mut self.list, &mut self.letters);
        self.sent();
        self.chip.draw(&self.list, 400, 240, 0.0)
    }
    fn sent(&mut self) {
        for u in self.letters.uploads() {
            self.chip.upload(&u);
        }
        let n = self.chip.count(&self.list);
        for (a, b) in self.most.iter_mut().zip([n.points, n.orders, n.triangles]) {
            *a = b.max(*a);
        }
    }
    fn shot(&mut self) -> Image {
        self.list();
        self.chip.draw(&self.list, 400, 240, 0.0)
    }
}
fn themes() -> [Box<dyn Theme>; 3] {
    [Box::<Shop>::default(), Box::<Lagoon>::default(), Box::<Book>::default()]
}
fn save(name: &str, i: &Image) {
    let p = root().join("shots/crates");
    std::fs::create_dir_all(&p).unwrap();
    let dress = std::env::args().nth(2).map_or(String::new(), |t| t + "-");
    i.save_png(&p.join(format!("{dress}{name}.png"))).unwrap();
}
/// Pictures in rows of `n`, read like text
fn rows(all: &[Image], n: usize) -> Image {
    let rows: Vec<Image> = all.chunks(n).map(|r| Image::beside(r, 4)).collect();
    Image::below(&rows, 4)
}
/// The album of the mock-ups where three boxes are full
const HOME: u32 = 72;

fn main() {
    let only = std::env::args().nth(1).unwrap_or_default();
    let on = |name: &str| name.contains(&only);
    if on("home") {
        let mut d = Desk::new(Demo::crowd(400), HOME);
        save("home", &d.shot().zoom(2));
        println!("home: {:?}", d.chip.count(&d.list));
        let eyes = d.chip.eyes(&d.list, 400, 240, 1.0);
        ft_soft::save_moving(&root().join("shots/crates/eyes.png"), &eyes, 250).unwrap();
        save("pair", &Image::beside(&eyes, 8));
    }
    if on("themes") {
        // the boxes as the themes dress them
        let mut all = vec![];
        for theme in themes() {
            let mut d = Desk::new(Demo::crowd(400), HOME);
            d.wear(&*theme);
            all.push(d.shot());
            println!("{}: {:?}, missing {:?}", theme.name()[1], d.chip.count(&d.list), d.chip.missing(&d.list));
            // and with a long name
            d.fly(45);
            all.push(d.shot());
            // the dearest there is: a long flight, and names on paper everywhere
            d.demo.late = (0..400).collect();
            d.fly(300);
            println!("  flying: {:?}", d.most);
        }
        save("themes", &rows(&all, 2).zoom(2));
    }
    if on("flip") {
        let mut d = Desk::new(Demo::crowd(400), HOME - 1);
        let mut all = vec![];
        for i in 0..16 {
            all.push(d.shot());
            d.step(1.0 / 60.0, |c, _| {
                if i == 0 {
                    c.step_by(1)
                }
            });
        }
        save("flip", &rows(&all, 4));
    }
    if on("next") {
        // out of one box into the next
        let mut d = Desk::new(Demo::crowd(400), 85);
        let mut all = vec![];
        for i in 0..16 {
            all.push(d.shot());
            d.step(1.0 / 40.0, |c, _| {
                if i == 0 {
                    c.step_by(1)
                }
            });
        }
        save("next", &rows(&all, 4));
        println!("next: {:?}", d.most);
    }
    if on("held") {
        let mut d = Desk::new(Demo::crowd(2000), 40);
        for _ in 0..100 {
            d.step(1.0 / 60.0, |c, m| c.push(1.0, m));
        }
        let mut all = vec![];
        for i in 0..16 {
            d.step(1.0 / 60.0, |c, m| c.push(if i < 6 { 1.0 } else { 0.0 }, m));
            all.push(d.shot());
        }
        save("held", &rows(&all, 4));
        println!("held: {:?}", d.most);
    }
    if on("letter") {
        let mut d = Desk::new(Demo::crowd(2000), 10);
        let mut all = vec![];
        for i in 0..32 {
            d.step(1.0 / 60.0, |c, _| {
                if i == 0 {
                    c.go(1445)
                }
            });
            if i % 2 == 0 {
                all.push(d.shot());
            }
        }
        save("letter", &rows(&all, 4));
        println!("letter: {:?}", d.most);
    }
    if on("label") {
        // a short name, a long one, a very long one, and a short one again
        let mut d = Desk::new(Demo::crowd(400), 44);
        let mut all = vec![];
        for (to, frames) in [(45, 8), (136, 0), (44, 8)] {
            if frames == 0 {
                d.fly(to);
                continue;
            }
            d.crates.go(to);
            for _ in 0..frames {
                d.step(1.0 / 60.0, |_, _| ());
                all.push(d.shot());
            }
        }
        save("label", &rows(&all, 4));
    }
    if on("late") {
        // the cover of the chosen record and one beside it arrive
        let mut demo = Demo::crowd(400);
        demo.late = vec![HOME, 90];
        let mut d = Desk::new(demo, HOME);
        let mut all = vec![];
        for _ in 0..12 {
            all.push(d.shot());
            d.demo.late.clear();
            d.step(1.0 / 60.0, |_, _| ());
        }
        save("late", &rows(&all, 4));
        println!("late: {:?}", d.most);
    }
    if on("one") {
        // other lists: a song, the next one, a sleeve for an artist
        let mut d = Desk::new(Demo::crowd(400), HOME);
        let mut all = vec![];
        for i in 0..31 {
            let (album, name, note) = match i {
                0 => (Some(HOME), "여름 끝의 버스", "오후네시"),
                1..=15 => (Some(80), "눈 오는 날", "눈사람클럽"),
                _ => (None, "Harbor Lane", "31곡"),
            };
            let image = d.one(album, name, note);
            if i % 2 == 1 || i == 0 {
                all.push(image);
            }
        }
        save("one", &rows(&all, 4));
        println!("one: {:?}", d.most);
    }
    if on("many") {
        // paper sleeves, long names, both languages, a single box
        let mut all = vec![];
        for (n, a, language) in
            [(400, 91, 1), (400, 80, 1), (400, 45, 1), (400, 136, 2), (1, 0, 1), (2, 1, 1), (0, 0, 1), (400, 399, 2)]
        {
            let mut demo = Demo::crowd(n);
            demo.settings[Setting::Language as usize] = language;
            all.push(Desk::new(demo, a).shot());
        }
        let mut d = Desk::new(Demo::crowd(400), HOME);
        for (name, note) in [
            ("새벽 두 시에 문을 닫는 편의점 앞에서 우리가 나눈 이야기 (밴드 버전)", "느린우체국"),
            ("Everything We Left in the Back Seat on the Long Way Home", ""),
            ("東京の夜 あの日の電車", "カセットテープス"),
            ("Подмосковные вечера", "Оркестр"),
            ("Gypsy", "Björk & Sigur Rós"),
            ("#1", "가"),
        ] {
            // until it has come up
            for _ in 0..20 {
                d.one(None, name, note);
            }
            all.push(d.one(None, name, note));
        }
        save("many", &rows(&all, 2));
    }
}
