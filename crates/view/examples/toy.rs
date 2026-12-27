// SPDX-License-Identifier: MIT
//! Pictures of one toy, few and large ones, in shots/<id>/.
//!     cargo run --release -p ft-view --example toy <id> [part ...]
//! Parts, all of them if none is named: `still` beside the cassette, both eyes, eight sizes, costs; `round` from six sides;
//! `turned` as a pen turns it, both screens; `eyes` what each eye sees above (tools/eyes.py: how deep that is);
//! `states` every `shot` of art/<id>/show.txt; `films` every `film` of it, half as large.
//! `shake` the whole case moved with the pen, six resting poses and a shake of the console, both screens at 1:1.
//! `leaflet` the paper that lies there the first time, in Korean, in English and in the language of FT_LANG.
//!     FT_XX=xx.ftw … --features marks --example toy leaflets   which hints of all toys lose their end (tools/fits.sh)
//!     … toy <id> try <file>      the films of another file with the same words, 8 pictures a row, and what is heard in them: for a hand
//!                                that tries what nobody has thought of
//!     … toy <id> zoom <shot> upper|lower <x> <y> <w> <h>       that piece of a shot, four times as large
//!
//! art/<id>/show.txt is what a hand does, one deed a line, `#` begins a remark. Points are those of the lower screen, times seconds:
//!     new                 another one, as it comes out of the drawer
//!     to X Y [S]          the finger comes down there, or goes there within S seconds
//!     round X Y R A B S   the finger on a circle, from angle A to B, degrees, 0 on the right, up is 90
//!     up                  the finger is lifted
//!     hold KEYS [S]       buttons, `A` or `LEFT+Y`; `hold -` lets go
//!     pad X Y [S]         circle pad, -1 to 1            tilt X Y [S]
//!     roll A [S]          the whole console leans to the right by A degrees, 180 is upside down      pitch A [S]   its near edge sinks
//!     shake A HZ S        and is shaken to the right and left by A degrees, so often a second
//!     wait S
//!     jolt POWER [S]      the console is shaken up and down so hard, 0 to 1
//!     song MS             the song is there              play, pause, nothing
//!     cover N, cover -    another song with that cover of the demo songs, or with none but the small one
//!     cover late          another song whose covers are both still on their way: what is shown for one without any
//!     english             from now on the console speaks English, or the language whose file FT_LANG names (tools/words.py pack)
//!     title TEXT          the song that plays is called so, or it has no name           artist TEXT
//!     left B B ...        the next one comes out of the drawer as these bytes say (`Toy::save` in crates/toys)
//!     card                from now on the console has a card with the files of art/<id>/card
//!     full                the bin on the card has no room any more
//!     lens, lens -        from now on the console has a camera, which sees a cassette on the mat, or it has none
//!     blow N, blow -      from now on somebody blows into the microphone, so hard (1 to 32767), or there is none
//!     shot NAME           a picture of both screens         eyes NAME     what the left and the right eye see above
//!     film NAME N S       from here on, N pictures within S seconds
use ft_base::{files::Mem, time::Date};
use ft_draw::{Font, Group, List, Mat, Rgba, Tex, Type};
use ft_drawer::store;
use ft_soft::{Chip, Image, Level, Pic};
use ft_text::{marks, tongue};
use ft_view::{
    art,
    demo::Demo,
    model::{Eye, Playing, Seeing, Shot},
    scene::Moment,
    toy::{self, leaflet::Leaflet, room, Toy},
    words::{keep, Words},
    work::{Bench, Go, Work},
    Input, Intent, Keys, Setting,
};
use std::path::{Path, PathBuf};

const FRAME: f32 = 1.0 / 60.0;
/// Points in a line of the upper and of the lower screen
const WIDE: [usize; 2] = [400, 320];
/// For one eye: triangles, orders, points; bytes of pictures and shapes, of sounds
const MOST: [usize; 5] = [3500, 45, 3 * 400 * 240, 900_000, 500_000];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn part(i: &Image, x: usize, y: usize, w: usize, h: usize) -> Image {
    let (w, h) = (w.min(i.w.saturating_sub(x)), h.min(i.h.saturating_sub(y)));
    let rgb = (0..w * h).flat_map(|k| i.at(x + k % w.max(1), y + k / w.max(1))).collect();
    Image { w, h, rgb }
}
/// Smaller, each point the mean of what it covers
fn shrunk(i: &Image, w: usize) -> Image {
    let h = (i.h * w / i.w).max(1);
    let mut rgb = Vec::with_capacity(3 * w * h);
    for k in 0..w * h {
        let (x, y) = (k % w, k / w);
        let (xs, ys) = (x * i.w / w..((x + 1) * i.w).div_ceil(w), y * i.h / h..((y + 1) * i.h).div_ceil(h));
        let n = xs.len() * ys.len();
        let mut sum = [0usize; 3];
        ys.for_each(|y| xs.clone().for_each(|x| (0..3).for_each(|c| sum[c] += i.at(x, y)[c] as usize)));
        rgb.extend(sum.map(|s| (s / n) as u8));
    }
    Image { w, h, rgb }
}
/// Rows of `n` pictures
fn table(all: &[Image], n: usize) -> Image {
    Image::below(&all.chunks(n).map(|r| Image::beside(r, 8)).collect::<Vec<_>>(), 8)
}

struct Desk {
    chip: Chip,
    letters: Type,
    demo: Demo,
    now: u64,
    /// What the camera of the console sees, for how many pictures it has been open, and in how many the photograph is there
    lens: Option<[Image; 2]>,
    open: Option<u32>,
    shoots: Option<u32>,
    /// The card, and what is still to be done with it
    card: Mem,
    works: Vec<Work>,
    /// Which toy this is
    number: u8,
    /// Sounds since a film began: in which picture, which one
    heard: Vec<(usize, u16)>,
    steps: usize,
}
impl Desk {
    fn new(number: u8, groups: &[u16]) -> Desk {
        let mut chip = Chip::new();
        for &g in groups {
            let name = format!("assets/{}.ftg", art::GROUPS[g as usize]);
            let file = std::fs::read(root().join(&name)).unwrap_or_else(|e| panic!("{name}: {e}"));
            chip.load(g, &Group::parse(file).unwrap());
        }
        let mut letters = Type::new();
        let fonts = [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen];
        for (f, name) in fonts.into_iter().zip(["small", "body", "bold", "title", "pen"]) {
            letters.add(f, std::fs::read(root().join(format!("assets/fonts/{name}.ftf"))).unwrap()).unwrap();
        }
        let mut demo = Demo::new();
        demo.status.language = 1;
        let mut d = Desk {
            chip,
            letters,
            demo,
            now: 1000,
            lens: None,
            open: None,
            shoots: None,
            card: Mem::new(),
            works: Vec::new(),
            number,
            heard: Vec::new(),
            steps: 0,
        };
        d.cover(0);
        d
    }
    /// The big cover of the song that plays: a small one, twice as large
    fn cover(&mut self, n: usize) {
        let small = Group::parse(std::fs::read(root().join("assets/demo.ftg")).unwrap()).unwrap();
        let from = Pic::read(&small.entries[n], small.bytes(&small.entries[n]));
        let points: Vec<_> = (0..256 * 256).map(|i| from.at((i % 256) * 128 + 64, (i / 256) * 128 + 64, 0)).collect();
        // in tiles of 8 x 8, as the program has it from the card
        let tiled = (0..256 * 256).flat_map(|i| {
            let part = |from: usize| (i >> from & 1) | (i >> (from + 2) & 1) << 1 | (i >> (from + 4) & 1) << 2;
            let [r, g, b, _] = points[(i / 2048 * 8 + part(1)) * 256 + i / 64 % 32 * 8 + part(0)].map(u16::from);
            (r >> 3 << 11 | g >> 2 << 5 | b >> 3).to_le_bytes()
        });
        self.demo.picture = Some(tiled.collect());
        self.demo.cover = true;
        self.chip.set(Tex::COVER, Pic { levels: vec![Level { w: 256, h: 256, points }], ..from });
    }
    fn lens(&mut self, there: bool) {
        self.lens = there.then(|| {
            let mut t = toy::toy(toy::CASSETTE).unwrap();
            self.idle(&mut *t);
            let l = self.lists(&mut *t);
            [-1.0, 1.0].map(|eye| self.paint(&l[0], 400, eye))
        });
        let Some(eyes) = &self.lens else { return };
        let small = Group::parse(std::fs::read(root().join("assets/demo.ftg")).unwrap()).unwrap();
        let from = Pic::read(&small.entries[0], small.bytes(&small.entries[0]));
        for (tex, i) in [Tex::EYE, Tex::EYE_RIGHT].into_iter().zip(eyes) {
            let points = i.rgb.chunks(3).map(|p| [p[0], p[1], p[2], 255]).collect();
            self.chip.set(tex, Pic { levels: vec![Level { w: i.w, h: i.h, points }], ..from.clone() });
        }
    }
    /// The camera takes 0.7 s to open and half a second for a photograph.
    fn look(&mut self) {
        let Some([i, _]) = &self.lens else {
            self.demo.seeing = Seeing::Off;
            return;
        };
        self.open = self.open.map(|n| n + 1);
        self.demo.seeing = match self.open {
            None => Seeing::Off,
            Some(n) if n < 42 => Seeing::Opening,
            Some(n) => Seeing::Yes(n),
        };
        self.shoots = self.shoots.map(|n| n.saturating_sub(1));
        if self.shoots == Some(0) {
            self.shoots = None;
            let of = |k: usize| i.at(k % 640 * i.w / 640, k / 640 * i.h / 480).map(u16::from);
            let left = (0..640 * 480).map(of).map(|[r, g, b]| r >> 3 << 11 | g >> 2 << 5 | b >> 3).collect();
            *self.demo.shot.borrow_mut() = Some(Shot::Picture { w: 640, h: 480, left, right: None });
        }
    }
    /// One picture of 1/60 s. What the toy asks the player for happens.
    fn step(&mut self, toy: &mut dyn Toy, i: Input) -> bool {
        let mut out = Vec::new();
        self.now += if self.now % 3 == 0 { 16 } else { 17 };
        if self.demo.state == Playing::Yes {
            self.demo.ms += 1000 / 60;
        }
        self.look();
        let m = Moment { model: &self.demo, dt: FRAME, time: 0.0, tilt: i.tilt, depth: i.depth };
        let moves = toy.step(&m, &Input { now: self.now, dt: 16, ..i }, &mut out);
        self.steps += 1;
        for o in &out {
            match o {
                Intent::Sound(n, ..) => self.heard.push((self.steps, *n)),
                Intent::Seek(ms) => self.demo.ms = *ms,
                Intent::Toggle if self.demo.state == Playing::Yes => self.demo.state = Playing::Paused,
                Intent::Toggle => self.demo.state = Playing::Yes,
                Intent::Eye(e) => self.open = (*e != Eye::Off).then_some(0),
                Intent::Shoot(_) => self.shoots = Some(30),
                Intent::Work(w) => self.works.push(w.clone()),
                _ => {}
            }
        }
        let b = Bench::new(&self.card, (true, true), Date::default(), self.now as u32, false);
        self.works.retain(|w| w.step(&b) != Go::Over);
        moves
    }
    /// It goes back into the drawer: what it leaves behind is on the card.
    fn leave(&mut self, toy: &mut dyn Toy) {
        let mut out = Vec::new();
        toy.leave(&mut out);
        self.works.extend(out.into_iter().filter_map(|i| if let Intent::Work(w) = i { Some(w) } else { None }));
        let b = Bench::new(&self.card, (true, true), Date::default(), self.now as u32, false);
        for w in self.works.drain(..) {
            while w.step(&b) != Go::Over {}
        }
        let mut gone = Vec::new();
        toy.uploads(&mut gone);
        gone.iter().for_each(|u| self.chip.upload(u));
    }
    /// Everything below `dir` is on the card.
    fn insert(&mut self, dir: &Path, at: &str) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let to = format!("{at}/{}", e.file_name().to_str().unwrap());
            match e.path() {
                d if d.is_dir() => self.insert(&d, &to),
                f => self.card.put(&to, std::fs::read(f).unwrap()),
            }
        }
    }
    /// A second and a half in which nobody touches it
    fn idle(&mut self, toy: &mut dyn Toy) {
        for _ in 0..90 {
            self.step(toy, Input::default());
        }
    }
    fn paint(&mut self, l: &List, wide: usize, eye: f32) -> Image {
        self.letters.uploads().iter().for_each(|u| self.chip.upload(u));
        assert_eq!(self.chip.missing(l), [], "pictures that no group holds");
        self.chip.draw(l, wide, 240, eye)
    }
    fn lists(&mut self, toy: &mut dyn Toy) -> [List; 2] {
        let mut lists: [List; 2] = Default::default();
        let m = Moment { model: &self.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        self.letters.begin();
        toy.top(&m, &mut lists[0], &mut self.letters);
        toy.bottom(&m, &mut lists[1], &mut self.letters);
        let mut new = Vec::new();
        toy.uploads(&mut new);
        new.iter().for_each(|u| self.chip.upload(u));
        lists
    }
    /// The leaflet of the toy, unfolded, as it lies there the first time
    fn leaflet(&mut self, toy: &dyn Toy) -> Leaflet {
        self.demo.settings[Setting::Leaflets as usize] = 0;
        let mut paper = Leaflet::default();
        let m = Moment { model: &self.demo, dt: FRAME, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        for _ in 0..60 {
            paper.step(self.number, toy, &m, &Input::default(), &mut Vec::new());
        }
        paper
    }
    fn both(&mut self, toy: &mut dyn Toy) -> [Image; 2] {
        let l = self.lists(toy);
        [self.paint(&l[0], 400, 0.0), self.paint(&l[1], 320, 0.0)]
    }
    /// The thing alone on a plain ground
    fn alone(&mut self, toy: &mut dyn Toy, eye: room::Eye, lower: bool, ground: Rgba, wide: usize) -> Image {
        let mut l = List::default();
        l.clear(ground);
        self.letters.begin();
        let m = Moment { model: &self.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        toy.alone(&m, eye, lower, &mut l, &mut self.letters);
        self.paint(&l, wide, 0.0)
    }
}

fn keys(names: &str) -> Keys {
    let one = |n: &str| match n {
        "A" => Keys::A,
        "B" => Keys::B,
        "X" => Keys::X,
        "Y" => Keys::Y,
        "LEFT" => Keys::LEFT,
        "RIGHT" => Keys::RIGHT,
        "UP" => Keys::UP,
        "DOWN" => Keys::DOWN,
        _ => Keys::default(),
    };
    names.split('+').fold(Keys::default(), |a, n| a | one(n))
}
/// Everything that `show.txt` asks for: pictures by name, films by name
struct Show {
    shots: Vec<(String, [Image; 2])>,
    /// And what is heard in it: after how many pictures, which sound
    films: Vec<(String, Vec<Image>, Vec<(f32, u16)>)>,
}
/// The console leans to the right and with its near edge down, in degrees: the ground, and what a tilt says of it
fn leaning(i: &mut Input, roll: f32, pitch: f32) {
    let ((s, c), (p, q)) = (roll.to_radians().sin_cos(), pitch.to_radians().sin_cos());
    i.ground = [s * q, -c * q, p];
    i.tilt = ((s * 2.0).clamp(-1.0, 1.0), (p * 2.0).clamp(-1.0, 1.0));
}
fn show(d: &mut Desk, make: &dyn Fn() -> Box<dyn Toy>, dir: &Path, file: &Path, films: bool) -> Show {
    let (text, card) = (std::fs::read_to_string(file).unwrap_or_default(), dir.join("card"));
    let mut out = Show { shots: Vec::new(), films: Vec::new() };
    let (mut toy, mut hand) = (make(), Input::default());
    // pictures that are still to be taken, frames between two of them, frames since the last one
    let mut film = (0usize, 1.0f32, 0.0f32);
    // the dearest pictures on the way, which no shot shows: triangles, orders and points of each screen, and the line they belong to
    let mut dear = [[(0usize, 0usize); 3]; 2];
    let mut lean = (0.0, 0.0);
    for (n, line) in text.lines().enumerate() {
        let words: Vec<&str> = line.split('#').next().unwrap_or("").split_whitespace().collect();
        let Some((&what, rest)) = words.split_first() else { continue };
        let num = |k: usize| rest.get(k).and_then(|w| w.parse::<f32>().ok());
        let get = |k: usize| num(k).unwrap_or_else(|| panic!("show.txt, line {}: a number is missing: {line}", n + 1));
        let (was, mut long) = (hand, 0.0);
        let mut ring = None;
        let (leant, mut shaken) = (lean, None);
        match what {
            "new" => {
                d.leave(&mut *toy);
                lean = (0.0, 0.0);
                (toy, hand, d.demo.state) = (make(), Input::default(), Playing::Yes)
            }
            "to" => (hand.touch, long) = (Some((get(0), get(1))), num(2).unwrap_or(FRAME)),
            "round" => (ring, long) = (Some([0, 1, 2, 3, 4].map(get)), get(5)),
            "up" => (hand.touch, long) = (None, FRAME),
            "hold" => (hand.keys, long) = (keys(rest.first().unwrap_or(&"-")), num(1).unwrap_or(FRAME)),
            "pad" => (hand.pad, long) = ((get(0), get(1)), num(2).unwrap_or(FRAME)),
            "tilt" => (hand.tilt, long) = ((get(0), get(1)), num(2).unwrap_or(FRAME)),
            "roll" => (lean.0, long) = (get(0), num(1).unwrap_or(FRAME)),
            "pitch" => (lean.1, long) = (get(0), num(1).unwrap_or(FRAME)),
            "shake" => (shaken, long) = (Some((get(0), get(1))), get(2)),
            "jolt" => long = num(1).unwrap_or(FRAME),
            "wait" => long = get(0),
            "song" => d.demo.ms = get(0) as u32,
            "play" => d.demo.state = Playing::Yes,
            "pause" => d.demo.state = Playing::Paused,
            "nothing" => d.demo.state = Playing::Nothing,
            "cover" => {
                d.demo.at += 1;
                d.demo.late = if rest == ["late"] { (0..99).collect() } else { Vec::new() };
                match num(0) {
                    Some(n) => d.cover(n as usize),
                    None => (d.demo.cover, d.demo.picture) = (false, None),
                }
            }
            "blow" => d.demo.breath = rest.first().and_then(|n| n.parse().ok()),
            "lens" => d.lens(rest.is_empty()),
            "card" => d.insert(&card, ""),
            "full" => {
                let (from, day) = ("/3ds/Fliptune/Drawer/Musicbox/a.txt", Date::default());
                while store::room(&d.card).unwrap() > 0 {
                    d.card.put(from, "-");
                    store::trash_tune(&d.card, "a.txt", "", day).unwrap();
                }
            }
            "english" => {
                d.demo.settings[Setting::Language as usize] = language("FT_LANG").unwrap_or(2);
            }
            "title" | "artist" => {
                let i = d.demo.queue[d.demo.at].song as usize;
                let text = line.trim_start()[what.len()..].trim().to_string();
                let s = &mut d.demo.songs[i];
                *(if what == "title" { &mut s.name } else { &mut s.artist }) = text;
            }
            "left" => {
                let kept = rest.iter().map(|b| b.parse().unwrap()).collect();
                d.demo.kept.push((d.number, kept));
            }
            "eyes" => {
                d.lists(&mut *toy);
                let l = d.lists(&mut *toy);
                out.shots.push((rest.join(" "), [-1.0, 1.0].map(|eye| d.paint(&l[0], 400, eye))));
            }
            "shot" => {
                // as in the program: what is new in its own pictures is there with the next one
                d.lists(&mut *toy);
                let both = d.both(&mut *toy);
                // a state may cost more than the thing as it comes out of the drawer
                for (l, (on, wide)) in d.lists(&mut *toy).iter().zip([("upper", WIDE[0]), ("lower", WIDE[1])]) {
                    let n = d.chip.count_on(l, wide);
                    if n.triangles as usize > MOST[0] || n.orders as usize > MOST[1] || n.points as usize > MOST[2] {
                        let screens = n.points as f32 / 96_000.0;
                        let name = rest.join(" ");
                        println!(
                            "{name}, {on}: {} triangles, {} orders, {screens:.2} screens  TOO MUCH",
                            n.triangles, n.orders
                        );
                    }
                }
                out.shots.push((rest.join(" "), both));
            }
            "film" if films => {
                out.films.push((rest[0].into(), Vec::new(), Vec::new()));
                (d.heard, d.steps) = (Vec::new(), 0);
                film = (get(1) as usize, get(2) / FRAME / get(1), f32::MAX);
            }
            "film" => {}
            _ => panic!("show.txt, line {}: {what}?", n + 1),
        }
        let frames = (long / FRAME).round() as usize;
        for f in 1..=frames {
            let t = f as f32 / frames as f32;
            let mut i = hand;
            if let (Some(a), Some(b)) = (was.touch, hand.touch) {
                i.touch = Some((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            }
            if let Some([x, y, r, a, b]) = ring {
                let a = (a + (b - a) * t).to_radians();
                i.touch = Some((x + r * a.cos(), y - r * a.sin()));
                hand.touch = i.touch;
            }
            if lean != leant || shaken.is_some() {
                let (more, hz) = shaken.unwrap_or_default();
                let now = |a: f32, b: f32| a + (b - a) * t;
                let wave = more * (f as f32 * FRAME * hz * std::f32::consts::TAU).sin();
                leaning(&mut i, now(leant.0, lean.0) + wave, now(leant.1, lean.1));
                (hand.tilt, hand.ground) = (i.tilt, i.ground);
            }
            if what == "jolt" {
                i.shake = get(0) * (f as f32 * FRAME * 8.0 * std::f32::consts::PI).sin().abs();
            }
            d.step(&mut *toy, i);
            // the dearest picture of a private script is not looked for: that is most of the time
            let counted = file == dir.join("show.txt");
            for (k, (l, dear)) in counted.then(|| d.lists(&mut *toy)).iter().flatten().zip(&mut dear).enumerate() {
                let c = d.chip.count_on(l, WIDE[k]);
                for (new, old) in [c.triangles, c.orders, c.points].into_iter().zip(dear) {
                    *old = (*old).max((new as usize, n + 1));
                }
            }
            film.2 += 1.0;
            if film.0 > 0 && film.2 >= film.1 {
                (film.0, film.2) = (film.0 - 1, if film.2 > 1e9 { 0.0 } else { film.2 - film.1 });
                let both = d.both(&mut *toy).map(|i| shrunk(&i, i.w / 2));
                let now = out.films.last_mut().unwrap();
                now.1.push(Image::below(&both, 2));
                now.2 = d.heard.iter().map(|&(at, n)| (at as f32 / film.1, n)).collect();
            }
        }
    }
    for ([t, o, p], on) in dear.into_iter().zip(["upper", "lower"]) {
        if t.0 > MOST[0] || o.0 > MOST[1] || p.0 > MOST[2] {
            let screens = p.0 as f32 / 96_000.0;
            println!(
                "on the way, {on}: {} triangles in line {}, {} orders in line {}, {screens:.2} screens in line {}  TOO MUCH",
                t.0, t.1, o.0, o.1, p.1
            );
        }
    }
    out
}

/// The language whose file the variable names, `fr.ftw`, as a setting; the one of the longest words is in the place of one whose
/// nouns have a single form
fn language(variable: &str) -> Option<i32> {
    let path = PathBuf::from(std::env::var_os(variable)?);
    let i = tongue::by_code(path.file_stem()?.to_str()?).or(tongue::by_code("id"))?;
    keep(Words::load(&tongue::ALL[i], &std::fs::read(&path).ok()?)?);
    Some(i as i32 + 1)
}
/// What has no room on the leaflet of a toy
fn lost(number: u8) -> Vec<marks::Lost> {
    let mut d = Desk::new(number, &[art::DEMO]);
    d.demo.settings[Setting::Language as usize] = language("FT_XX").unwrap_or(2);
    marks::take();
    d.leaflet(&*toy::toy(number).unwrap()).draw(&mut List::default(), &mut d.letters);
    let mut all = marks::take();
    // a line that is too long lies over the edge of the screen as well
    all.retain(|l| l.2 == "cut");
    all
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let list = || (0..32).filter_map(|n| Some((n, art::GROUPS[toy::toy(n)?.group() as usize]))).collect::<Vec<_>>();
    if args == ["leaflets"] {
        for (number, id) in list() {
            for (text, points, how) in lost(number) {
                println!("lost\t{id}\tleaflet\txx\t{points}\t{how}\t{text}");
            }
        }
        return;
    }
    let Some(&(number, id)) = args.first().and_then(|a| list().into_iter().find(|t| t.1 == a)).as_ref() else {
        eprintln!("which one? made are: {:?}", list());
        std::process::exit(2);
    };
    let parts: Vec<&str> = args[1..].iter().map(|s| s.as_str()).collect();
    let wants = |p: &str| parts.is_empty() || parts.contains(&p);
    let make = || toy::toy(number).unwrap();
    // and the covers of the demo songs
    let mut groups = vec![make().group(), art::CASSETTE, art::DEMO];
    groups.extend_from_slice(make().also());
    groups.sort();
    groups.dedup();
    let mut d = Desk::new(number, &groups);
    let out = root().join("shots").join(id);
    std::fs::create_dir_all(&out).unwrap();
    let save = |name: &str, i: &Image| {
        i.save_png(&out.join(format!("{name}.png"))).unwrap();
        println!("shots/{id}/{name}.png  {} x {}", i.w, i.h);
    };
    let dir = root().join("art").join(id);

    if let [zoom, name, screen, x, y, w, h] = parts[..] {
        assert_eq!(zoom, "zoom", "zoom <shot> upper|lower <x> <y> <w> <h>");
        let s = show(&mut d, &make, &dir, &dir.join("show.txt"), false);
        let names: Vec<&str> = s.shots.iter().map(|s| s.0.as_str()).collect();
        let Some(k) = names.iter().position(|n| *n == name) else { panic!("no shot {name}, there are {names:?}") };
        let n = [x, y, w, h].map(|v| v.parse::<usize>().unwrap());
        save("zoom", &part(&s.shots[k].1[(screen == "lower") as usize], n[0], n[1], n[2], n[3]).zoom(4));
        return;
    }
    if let ["try", file] = parts[..] {
        let films = show(&mut d, &make, &dir, &root().join(file), true).films;
        for (name, _, heard) in &films {
            let all: Vec<String> = heard.iter().map(|(at, n)| format!("{at:.1}:{n}")).collect();
            println!("{name}: {} sounds {}", all.len(), all[..all.len().min(14)].join(" "));
        }
        let rows: Vec<Image> = films.iter().flat_map(|f| f.1.chunks(8)).map(|r| Image::beside(r, 2)).collect();
        for (k, page) in rows.chunks(6).enumerate() {
            save(&format!("try{}", k + 1), &Image::below(page, 6));
        }
        return;
    }
    if wants("still") {
        let mut pairs = Vec::new();
        let mut toys = [toy::toy(toy::CASSETTE).unwrap(), make()];
        for t in &mut toys {
            d.idle(&mut **t);
            pairs.push(Image::below(&d.both(&mut **t), 8));
        }
        let t = &mut toys[1];
        let l = d.lists(&mut **t);
        let (top, eye) = (d.paint(&l[0], 400, -1.0), d.paint(&l[0], 400, 1.0));
        let sizes: Vec<Image> = [200, 150, 112, 84].map(|w| shrunk(&top, w)).into();
        let small: Vec<Image> = [64, 48, 32, 24].map(|w| shrunk(&top, w)).into();
        let sizes =
            Image::below(&[Image::beside(&sizes[..2], 4), Image::beside(&[&sizes[2..], &small].concat(), 4)], 4);
        pairs.push(Image::below(&[eye, sizes], 8));
        // cassette, the toy with the picture of the left eye, that of the right eye; below it the sizes
        pairs[1] = Image::below(&[top, d.paint(&l[1], 320, 0.0)], 8);
        save("still", &Image::beside(&pairs, 8));
        for (l, (name, wide)) in l.iter().zip([("upper", WIDE[0]), ("lower", WIDE[1])]) {
            let n = d.chip.count_on(l, wide);
            let have = [n.triangles as usize, n.orders as usize, n.points as usize];
            let over = have.iter().zip(MOST).any(|(a, b)| *a > b);
            let screens = n.points as f32 / 96_000.0;
            let mark = if over { "  TOO MUCH" } else { "" };
            println!("{name}: {} triangles, {} orders, {screens:.2} screens of points{mark}", have[0], have[1]);
        }
        for (kind, most) in [("ftg", MOST[3]), ("fts", MOST[4])] {
            let size = std::fs::metadata(root().join(format!("assets/{id}.{kind}"))).map_or(0, |m| m.len() as usize);
            println!("assets/{id}.{kind}: {size} bytes of {most}{}", if size > most { "  TOO MUCH" } else { "" });
        }
        d.demo.state = Playing::Paused;
        let mut t = make();
        let awake = (0..900).filter(|_| d.step(&mut *t, Input::default())).count();
        println!("sleeps after {:.1} s{}", awake as f32 * FRAME, if awake == 900 { "  NEVER" } else { "" });
        d.demo.state = Playing::Yes;
    }
    if wants("round") {
        let mut t = make();
        d.idle(&mut *t);
        let far = t.hold(false).map_or(26.0, |h| -h.at[2]) * 1.08;
        let mut row = Vec::new();
        for (x, y, z) in [
            (0.0, 0.0, 0.0),
            (-0.6, 0.0, 0.2),
            (-1.35, 0.25, 0.0),
            (0.9, 0.5, 0.0),
            (0.0, std::f32::consts::PI, 0.0),
            (-0.5, 1.2, 0.0),
        ] {
            let view = Mat::moved(0.0, 0.0, -far) * Mat::turn_x(x) * Mat::turn_y(y) * Mat::turn_z(z);
            let eye = room::Eye::new(view, room::ZOOM[0], 400.0, far, 0.0);
            row.push(d.alone(&mut *t, eye, false, Rgba::hex(0x8FA5A0), 400));
        }
        save("round", &table(&row, 3));
    }
    if parts.contains(&"eyes") {
        let mut t = make();
        d.idle(&mut *t);
        let l = &d.lists(&mut *t)[0];
        let eyes = [-1.0, 1.0].map(|e| d.paint(l, 400, e));
        save("eyes", &Image::below(&eyes, 0));
    }
    if parts.contains(&"leaflet") {
        let both = [Some(1), Some(2), language("FT_LANG")].into_iter().flatten().map(|language| {
            d.demo.settings[Setting::Language as usize] = language;
            let mut t = make();
            d.idle(&mut *t);
            let mut paper = d.leaflet(&*t);
            let l = &mut d.lists(&mut *t)[1];
            paper.draw(l, &mut d.letters);
            d.paint(l, 320, 0.0)
        });
        let both: Vec<_> = both.collect();
        d.demo.settings[Setting::Language as usize] = 1;
        save("leaflet", &Image::beside(&both, 8));
    }
    if parts.contains(&"shake") {
        d.demo.state = Playing::Paused;
        let take = |d: &mut Desk, t: &mut dyn Toy, row: &mut Vec<Image>| {
            d.lists(t);
            row.push(Image::below(&d.both(t), 4));
        };
        for (pen, name) in [(true, "pen"), (false, "console")] {
            let mut t = make();
            d.idle(&mut *t);
            let mut row = Vec::new();
            take(&mut d, &mut *t, &mut row);
            for j in 0..365 {
                let wave = (j as f32 * std::f32::consts::PI / 10.).cos();
                let touch = (pen && j < 180).then_some((160. - 130. * wave, 12.));
                let tilt = if !pen && j < 180 { (0.22 * wave, 0.) } else { (0., 0.) };
                d.step(&mut *t, Input { touch, tilt, ..Input::default() });
                if [95, 98, 184, 203, 364].contains(&j) {
                    take(&mut d, &mut *t, &mut row)
                }
            }
            save(name, &table(&row, 3));
            d.demo.settings[Setting::Language as usize] = 2;
        }
        let mut row = Vec::new();
        for (x, y) in [(150, 0), (-150, 0), (0, 150), (0, -150), (300, 0), (95, 82)] {
            let mut t = make();
            d.idle(&mut *t);
            for j in 0..52 {
                let k = (j as f32 / 33.).min(1.);
                let a = if x < 0 { 307. } else { 8. };
                let b = if y < 0 { 188. } else { 8. };
                let touch = Some((a + x as f32 * k, b + y as f32 * k));
                d.step(&mut *t, Input { touch, ..Input::default() });
            }
            for _ in 0..180 {
                d.step(&mut *t, Input::default());
            }
            take(&mut d, &mut *t, &mut row);
        }
        save("held", &table(&row, 3));
        d.demo.settings[Setting::Language as usize] = 1;
        d.demo.state = Playing::Yes;
    }
    if parts.contains(&"turned") {
        // how far the pen goes, 30 points of it for each 18 degrees
        let ways = [
            (60, 0),
            (120, 0),
            (190, 0),
            (300, 0),
            (0, 70),
            (0, 150),
            (0, -70),
            (0, -150),
            (75, 60),
            (-110, 50),
            (-70, -60),
            (210, 90),
        ];
        let mut row = Vec::new();
        for (x, y) in ways {
            let mut t = make();
            d.idle(&mut *t);
            let from = (if x < 0 { 300.0 } else { 8.0 }, if y < 0 { 196.0 } else { 6.0 });
            for k in 0..=40 {
                let k = (k as f32 / 40.0).min(1.0);
                let touch = Some((from.0 + x as f32 * k, from.1 + y as f32 * k));
                d.step(&mut *t, Input { touch, ..Input::default() });
            }
            for _ in 0..30 {
                d.step(&mut *t, Input { touch: Some((from.0 + x as f32, from.1 + y as f32)), ..Input::default() });
            }
            let l = d.lists(&mut *t);
            for (l, (on, wide)) in l.iter().zip([("upper", WIDE[0]), ("lower", WIDE[1])]) {
                let n = d.chip.count_on(l, wide);
                let screens = n.points as f32 / 96_000.0;
                let much = n.triangles as usize > MOST[0] || n.orders as usize > MOST[1] || n.points as usize > MOST[2];
                let mark = if much { "  TOO MUCH" } else { "" };
                println!("{x} {y} {on}: {} triangles, {} orders, {screens:.2} screens{mark}", n.triangles, n.orders);
            }
            let both = [d.paint(&l[0], 400, 0.0), d.paint(&l[1], 320, 0.0)];
            row.push(Image::below(&both, 4));
        }
        save("turned", &shrunk(&table(&row, 4), 1224));
    }
    if wants("states") || wants("films") {
        let s = show(&mut d, &make, &dir, &dir.join("show.txt"), wants("films"));
        if wants("states") {
            for (k, page) in s.shots.chunks(6).enumerate() {
                println!("{}", page.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(" | "));
                let all: Vec<Image> = page.iter().map(|s| Image::below(&s.1, 4)).collect();
                save(&format!("states{}", k + 1), &table(&all, 3));
            }
        }
        for (k, page) in s.films.chunks(5).enumerate() {
            println!("{}", page.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(" / "));
            let rows: Vec<Image> = page.iter().map(|f| Image::beside(&f.1[..f.1.len().min(8)], 0)).collect();
            save(&format!("films{}", k + 1), &Image::below(&rows, 8));
        }
    }
}
