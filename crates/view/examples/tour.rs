// SPDX-License-Identifier: MIT
//! Every screen of the player as pictures, reached with a made-up hand. Sheets of twelve screens at 1:1, in shots/tour/:
//!     cargo run --release -p ft-view --example tour <theme> [part ...]
//!     cargo run --release -p ft-view --example tour <theme> zoom <screen> x y w h [<screen> x y w h ...]      a place at 4:1
//!     cargo run --release -p ft-view --example tour <theme> one <screen> ...      each screen a picture of its own
//! A theme is `shop`, `lagoon`, `book` or an id of `themes::ALL`, finished or not; or several with commas, or `offers`.
//! Parts: `lower`, `lists`, `upper`, `states` (one or two sheets each, seconds), `moving` (the scene in steps of 1/8 second, then
//! at rest), `all` (every state in both languages and sizes, as many sheets as it takes; also counts what the console has to do). Any other
//! word: the states whose names begin with it, such as `rest` for the savers or `long` for long names.
//!     FT_XX=xx.ftw cargo run --release -p ft-view --features marks --example tour <theme> lost      which words lose their end, in the
//! language with the longest words of all: `tools/fits.sh`
//!     cargo run --release -p ft-view --example tour <theme> sums [look ...]      a number for each screen instead of pictures: whoever
//! compares two versions sees which screens have changed, and what the console has to do at most
//!     FT_LANG=fr.ftw cargo run … --example tour <theme> …      that language (tools/words.py pack) in the place of English
//! A screen is written as on the sheets: `play/l`, `play/u` (lower, upper), with `en:`, `large:`, `en-large:` in front for others
//! than the ordinary Korean ones.
use ft_draw::{Font, Group, List, Rect, Rgba, Tex, Type};
use ft_drawer::sticky::{self, Slip, Slips, SHOWN};
use ft_soft::{Chip, Image, Level, Pic};
use ft_text::{marks, tongue};
use ft_view::{
    art,
    demo::{notes, Demo},
    keys::{self, Key},
    model::{Cover, Line, Model, Playing, Shelf},
    scene::Moment,
    skin::{self, at, Feel, Page, Pen, Way},
    stuck, themes,
    toy::drawer,
    words::{keep, words, Words},
    Input, Intent, Keys, Setting, View,
};
use std::{
    path::{Path, PathBuf},
    sync::{atomic::AtomicUsize, atomic::Ordering, Mutex, OnceLock},
};

/// Files that every hand needs, read once
struct Files {
    root: PathBuf,
    fonts: Vec<Vec<u8>>,
    groups: Vec<Option<Vec<u8>>>,
}
impl Files {
    fn read() -> Files {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let font = |n: &str| std::fs::read(root.join(format!("assets/fonts/{n}.ftf"))).unwrap();
        let group = |n: &&str| std::fs::read(root.join(format!("assets/{n}.ftg"))).ok();
        Files {
            fonts: ["small", "body", "bold", "title", "pen"].map(font).into(),
            groups: art::GROUPS.iter().map(group).collect(),
            root,
        }
    }
    fn chip(&self, groups: &[u16]) -> Chip {
        let mut chip = Chip::new();
        for &g in groups {
            if let Some(d) = &self.groups[g as usize] {
                chip.load(g, &Group::parse(d.clone()).unwrap());
            }
        }
        // the cover of the song that plays is twice as large as the small ones
        let small = Group::parse(self.groups[art::DEMO as usize].clone().unwrap()).unwrap();
        let first = Pic::read(&small.entries[0], small.bytes(&small.entries[0]));
        let points = (0..256 * 256).map(|i| first.at((i % 256) * 128 + 64, (i / 256) * 128 + 64, 0)).collect();
        chip.set(Tex::COVER, Pic { levels: vec![Level { w: 256, h: 256, points }], ..first });
        chip
    }
}
#[derive(Clone, Copy)]
struct Look {
    theme: i32,
    korean: bool,
    large: bool,
}
impl Look {
    fn language(self) -> i32 {
        if self.korean {
            1
        } else {
            longest().or(other()).unwrap_or(2)
        }
    }
    fn words(self) -> &'static Words {
        words(self.language())
    }
}
/// The language of `tools/fits.sh`, in the place of one whose nouns have a single form
fn longest() -> Option<i32> {
    static LONGEST: OnceLock<Option<i32>> = OnceLock::new();
    *LONGEST.get_or_init(|| language("FT_XX"))
}
/// The language of the pictures in the place of English
fn other() -> Option<i32> {
    static OTHER: OnceLock<Option<i32>> = OnceLock::new();
    *OTHER.get_or_init(|| language("FT_LANG"))
}
/// The file that the variable names, `fr.ftw`: its number in the settings
fn language(variable: &str) -> Option<i32> {
    let path = PathBuf::from(std::env::var_os(variable)?);
    let code = path.file_stem().and_then(|s| s.to_str()).unwrap();
    let i = tongue::by_code(code).or(tongue::by_code("id")).unwrap();
    keep(Words::load(&tongue::ALL[i], &std::fs::read(&path).unwrap()).unwrap());
    Some(i as i32 + 1)
}
const LOOKS: [&str; 4] = ["ko", "en", "large", "en-large"];
/// The most that any state of a theme asks of the console: triangles, orders, points in screens
#[derive(Clone, Default)]
struct Most([(f32, String); 6]);

/// Somebody who uses the player, and a camera
struct Hand<'a> {
    files: &'a Files,
    look: Look,
    /// Names of the states that are still wanted; `None`: all. When there are none left the hand does nothing any more.
    wanted: Option<Vec<String>>,
    chip: Chip,
    view: View,
    demo: Demo,
    now: u64,
    /// A finger is on the glass, on something that has changed sides
    down: bool,
    sum: Option<f32>,
    pad: (f32, f32),
    shots: Vec<Shot>,
    most: Most,
}
/// One state: its name, the upper and the lower screen
struct Shot {
    name: String,
    screens: [Image; 2],
}
impl<'a> Hand<'a> {
    fn new(files: &'a Files, look: Look, wanted: Option<Vec<String>>) -> Hand<'a> {
        let theme = skin::theme(look.theme).group();
        let mut groups = vec![
            art::UI,
            art::CRATES,
            art::DEMO,
            art::FACE,
            art::THUMBS,
            drawer::GROUP,
            art::CASSETTE,
            art::SAVERS,
            theme,
        ];
        groups.extend(art::records::bundle(theme));
        let view = View::new(files.fonts.clone()).unwrap();
        let chip = files.chip(&groups);
        let mut h = Hand {
            files,
            look,
            wanted,
            chip,
            view,
            demo: Demo::new(),
            now: 0,
            down: false,
            sum: None,
            pad: (0.0, 0.0),
            shots: vec![],
            most: Most::default(),
        };
        h.restart(Demo::new());
        h
    }
    /// The player is started with this in its card.
    fn restart(&mut self, demo: Demo) {
        self.view = View::new(self.files.fonts.clone()).unwrap();
        self.demo = demo;
        let set = &mut self.demo.settings;
        for (s, v) in [
            (Setting::Theme, self.look.theme),
            (Setting::Language, self.look.language()),
            (Setting::Letters, self.look.large as i32),
            (Setting::Opening, 0),
            (Setting::Dim, 0),
        ] {
            set[s as usize] = v;
        }
        self.demo.sort();
        self.wait(500);
        if skin::theme(self.look.theme).way() == Way::Wheel {
            // the ordinary lists first, the wheel has a walk of its own
            let (x, y) = at::SHOW.middle();
            self.press(Keys::B);
            self.tap(x, y);
            self.tap(at::TABS[0].middle().0, 14.0);
        }
    }
    fn over(&self) -> bool {
        self.wanted.as_ref().is_some_and(|w| w.is_empty())
    }
    fn frame(&mut self, touch: Option<(f32, f32)>, keys: Keys) {
        if self.over() {
            return;
        }
        self.now += 16;
        // the places of the ordinary screens, where they are in a language that is read from the right
        self.sum = touch.and_then(|at| match self.down {
            true => self.sum,
            false => self.view.turned_at(&self.demo, at),
        });
        self.down = touch.is_some();
        let touch = touch.map(|(x, y)| (self.sum.map_or(x, |sum| sum - x), y));
        let i = Input { now: self.now, dt: 16, keys, touch, pad: self.pad, depth: 1.0, ..Input::default() };
        let mut out = vec![];
        self.view.frame(&self.demo, &i, &mut out);
        out.iter().filter(|o| !matches!(o, Intent::Sound(..))).for_each(|o| self.demo.obey(o));
        self.demo.pass(16);
        for u in self.view.uploads() {
            self.chip.upload(&u);
        }
    }
    fn wait(&mut self, ms: u32) {
        (0..ms.div_ceil(16)).for_each(|_| self.frame(None, Keys(0)));
    }
    fn hold(&mut self, x: f32, y: f32, ms: u32) {
        (0..ms.div_ceil(16)).for_each(|_| self.frame(Some((x, y)), Keys(0)));
    }
    fn tap(&mut self, x: f32, y: f32) {
        self.wait(48);
        self.hold(x, y, 50);
        self.wait(400);
    }
    fn drag(&mut self, from: (f32, f32), to: (f32, f32), ms: u32) {
        let n = (ms / 16) as i32;
        for i in 0..=n {
            let k = i as f32 / n as f32;
            self.frame(Some((from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k)), Keys(0));
        }
    }
    fn press(&mut self, k: Keys) {
        (0..4).for_each(|_| self.frame(None, k));
        self.wait(400);
    }
    fn times(&mut self, k: Keys, n: usize) {
        (0..n).for_each(|_| {
            (0..4).for_each(|_| self.frame(None, k));
            self.wait(48);
        });
        self.wait(400);
    }
    fn tab(&mut self, i: usize) {
        let (x, y) = at::TABS[i].middle();
        self.tap(x, y);
    }
    fn small(&mut self, i: usize) {
        let (x, y) = at::SMALL[i].middle();
        self.tap(x, y);
    }
    /// One of the eight kinds of shelves, from any page
    fn shelf(&mut self, kind: usize) {
        // an open sheet takes the first touch, and the tab of the list opens one when it is in front already
        self.tab(0);
        self.tab(0);
        self.tab(1);
        self.press(Keys::X);
        self.tap_shelf_choice(kind);
        self.wait(1200);
    }
    fn tap_shelf_choice(&mut self, kind: usize) {
        let rows = if skin::theme(self.look.theme).way() == Way::Wheel { 10.0 } else { 9.0 };
        self.tap(110.0, 31.0 + (kind as f32 + 0.5) * (168.0 / rows));
    }
    fn key(&mut self, key: Key) {
        let (x, y) = keys::Face::LATIN.places().find(|k| k.0 == key).unwrap().1.middle();
        self.hold(x, y, 40);
        self.wait(60);
    }
    fn wipe(&mut self) {
        let (x, y) = keys::Face::LATIN.places().find(|k| k.0 == Key::Back).unwrap().1.middle();
        self.hold(x, y, 3000);
        self.wait(100);
    }
    fn type_in(&mut self, letters: &str) {
        for c in letters.chars() {
            if c == ' ' {
                self.key(Key::Space);
                continue;
            }
            let all = ["ㅂㅈㄷㄱㅅㅛㅕㅑㅐㅔㅁㄴㅇㄹㅎㅗㅓㅏㅣㅋㅌㅊㅍㅠㅜㅡ", "qwertyuiopasdfghjklzxcvbnm"];
            let i = all.iter().find_map(|s| s.chars().position(|k| k == c)).unwrap();
            self.key(Key::Letter(i as u8));
        }
        self.wait(300);
    }
    /// Is this state wanted? Then it is ticked off.
    fn wants(&mut self, name: &str) -> bool {
        let Some(w) = &mut self.wanted else { return true };
        let n = w.len();
        w.retain(|s| s != name);
        w.len() < n || w.iter().any(|s| s.strip_suffix('*').is_some_and(|s| name.starts_with(s)))
    }
    /// Takes a picture of both screens.
    fn shot(&mut self, name: &str) {
        if !self.wants(name) {
            return;
        }
        if longest().is_some() {
            return self.lost(name);
        }
        let v = &self.view;
        for l in [&v.top, &v.bottom] {
            // the console leaves such an order out, and so does the picture
            let mut gone: Vec<_> = self.chip.missing(l).into_iter().map(|t| t.0).collect();
            gone.dedup();
            if !gone.is_empty() {
                println!("{} {name}: no picture {gone:#05x?}", id(self.look.theme));
            }
        }
        for (i, (l, w)) in [(&v.top, 400), (&v.bottom, 320)].into_iter().enumerate() {
            let n = self.chip.count(l);
            let shares = [n.triangles as f32, n.orders as f32, n.points as f32 / (w * 240) as f32];
            for (k, value) in shares.into_iter().enumerate() {
                let most = &mut self.most.0[3 * i + k];
                if value > most.0 {
                    *most = (value, name.into());
                }
            }
        }
        let screens = [self.chip.draw(&v.top, 400, 240, 0.0), self.chip.draw(&v.bottom, 320, 240, 0.0)];
        self.shots.push(Shot { name: name.into(), screens });
    }
    /// Words cut since the last time, and those that lie across an edge at this moment
    fn lost(&mut self, name: &str) {
        let mut all = marks::take();
        all.retain(|l| l.2 == "cut");
        self.view.again();
        self.frame(None, Keys(0));
        all.extend(marks::take());
        let (theme, large) = (id(self.look.theme), if self.look.large { "xx-large" } else { "xx" });
        for (text, points, how) in all {
            println!("lost\t{theme}\t{name}\t{large}\t{points}\t{how}\t{text}");
        }
    }
    /// Left and right eye of the upper screen, with all the depth there is
    fn both_eyes(&mut self, name: &str) {
        if self.wants(name) && longest().is_none() {
            let screens = self.chip.eyes(&self.view.top, 400, 240, 1.0);
            self.shots.push(Shot { name: name.into(), screens });
        }
    }
}

/// A typed note of the most common kind, a drawn one, a long one
fn slips(song: u64) -> Slips {
    let mut line = vec![0; SHOWN.0 * SHOWN.1];
    for i in 0..900 {
        let a = i as f32 * 0.02;
        let (x, y) = (64.0 + (30.0 + 6.0 * (5.0 * a).sin()) * a.cos(), 50.0 + 28.0 * a.sin());
        (0..9).for_each(|k| line[(y as usize + k / 3) * SHOWN.0 + x as usize + k % 3] = 0x8000 | 22 << 10 | 8 << 5 | 6);
    }
    let one = |at, color, look| Slip { path: String::new(), at, color, look, fresh: false };
    let long =
        "Nobody told me the bridge was this good. Rain on the window, third seat from the back, and then those drums";
    let list = vec![
        one(None, 0, sticky::Look::Words("여기서부터 창밖 보기\n비 오는 날에만".into())),
        one(Some(80_000), 2, sticky::Look::Dots(line)),
        one(Some(81_000), 1, sticky::Look::Words(long.into())),
    ];
    Slips { list, song, stamp: song as u32 }
}
/// Sticky notes on the song that plays
fn notes_on_it(h: &mut Hand) {
    let demo = |h: &Hand| {
        let mut d = Demo::new();
        (d.ms, d.slips) = (3000, Some(slips(1 + h.now)));
        d
    };
    h.restart(demo(h));
    h.shot("stuck");
    h.wait(5680);
    h.shot("stuck-folds");
    h.wait(800);
    h.shot("stuck-corner");
    let (x, y) = stuck::TOUCH.middle();
    h.tap(x, y);
    h.tap(x, y);
    h.wait(600);
    h.shot("stuck-drawn");
    h.tap(x, y);
    h.wait(600);
    h.shot("stuck-long");
    for (i, name) in [(1, "stuck-cover"), (2, "stuck-wave")] {
        h.restart(demo(h));
        h.demo.settings[Setting::Upper as usize] = i;
        h.wait(700);
        h.shot(name);
    }
}
/// Playing, the menu, words, volume, notes, the opening
fn playing(h: &mut Hand) {
    h.shot("play");
    // The same jacket should fill exactly the middle 240x240 in all of these.
    if h.wanted.as_ref().is_some_and(|names| names.iter().any(|n| n.starts_with("jacket"))) {
        let mut demo = Demo::new();
        demo.settings[Setting::Upper as usize] = 1;
        h.restart(demo);
        h.wait(750);
        h.shot("jacket");
        h.both_eyes("jacket-eyes");
        h.demo.status.loud = 22;
        h.wait(200);
        h.shot("jacket-volume");
        h.demo.status.charging = true;
        h.demo.status.sleep = Some(120);
        h.demo.status.scan = Some((812, 1540));
        h.wait(1750);
        h.shot("jacket-all");
        h.demo.status.scan = Some((112305, 228012));
        h.demo.status.sleep = None;
        h.demo.status.after_song = true;
        h.demo.status.charging = false;
        h.demo.status.battery = 1;
        h.wait(250);
        h.shot("jacket-end");
        h.demo.status.scan = None;
        h.demo.status.after_song = false;
        h.demo.cover = false;
        h.demo.late = vec![h.demo.now().album.unwrap()];
        h.wait(96);
        h.shot("jacket-out");
        h.wait(350);
        h.shot("jacket-paper");
        h.demo.cover = true;
        h.demo.late.clear();
        h.wait(96);
        h.shot("jacket-in");
        h.wait(350);
        h.shot("jacket-restored");
        h.restart(Demo::new());
    }
    let history = h.wanted.as_ref().is_none_or(|names| names.iter().any(|n| n.starts_with("history")));
    if history {
        let mut demo = Demo::new();
        demo.settings[Setting::Upper as usize] = 3;
        let restore = Demo::new();
        h.restart(demo);
        h.wait(8200);
        h.shot("history");
        h.restart(restore);
    }
    h.both_eyes("play-eyes");
    let (x, y, _) = at::BIG[1];
    h.hold(x, y, 160);
    h.shot("play-down");
    h.wait(400);
    h.shot("play-paused");
    h.press(Keys::A);
    h.drag((at::LINE.x + 10.0, 62.0), (210.0, 66.0), 300);
    h.shot("play-seek");
    h.drag((210.0, 66.0), (210.0, 150.0), 100);
    h.small(0);
    h.small(1);
    h.small(1);
    h.shot("play-repeat");
    h.press(Keys::X);
    h.shot("menu");
    h.times(Keys::DOWN, 1);
    h.press(Keys::A);
    h.wait(2500);
    h.press(Keys::A);
    h.shot("menu-ab");
    h.times(Keys::DOWN, 1);
    h.press(Keys::A);
    h.shot("menu-sleep");
    h.times(Keys::DOWN, 2);
    h.press(Keys::A);
    h.shot("menu-sleep-set");
    h.times(Keys::DOWN, 1);
    h.press(Keys::A);
    h.wait(1700);
    h.shot("eq");
    h.press(Keys::X);
    h.shot("eq-presets");
    h.press(Keys::B);
    let (x, y) = (at::EQ[6].middle().0, at::EQ[6].y + 58.0);
    h.hold(x, y, 60);
    h.drag((x, y), (x, y - 25.0), 200);
    h.hold(x, y - 25.0, 100);
    h.shot("eq-held");
    h.demo.settings[Setting::Eq as usize] = 0;
    h.press(Keys::B);
    h.press(Keys::X);
    h.times(Keys::DOWN, 4);
    h.press(Keys::A);
    h.times(Keys::DOWN, 1);
    h.press(Keys::A);
    h.wait(600);
    h.shot("hands-upper");
    h.shot("above-cover");
    h.demo.cover = false;
    h.demo.late = vec![h.demo.now().album.unwrap()];
    h.wait(600);
    h.shot("above-cover-none");
    h.demo.cover = true;
    h.demo.late.clear();
    h.times(Keys::DOWN, 1);
    h.press(Keys::A);
    h.demo.state = Playing::Yes;
    h.wait(900);
    h.shot("above-wave");
    h.demo.state = Playing::Paused;
    h.demo.settings[Setting::Upper as usize] = 0;
    h.press(Keys::B);
    h.times(Keys::DOWN, 3);
    h.press(Keys::A);
    h.shot("menu-info");
    h.press(Keys::B);
    h.press(Keys::B);
    h.shot("play-ab-sleep");
    h.hold(at::SMALL[3].middle().0, at::SMALL[3].middle().1, 50);
    h.wait(65);
    h.shot("menu-opens");
    h.press(Keys::B);
    h.small(2);
    h.wait(600);
    h.shot("lyrics");
    let one = h.demo.lines.clone();
    h.demo.lines = one.clone();
    for (i, l) in h.demo.lines.iter_mut().enumerate() {
        l.text += [
            "\nThe last bus is late again",
            "\n夏の終わりのバスはまだ来ない",
            "\nand nobody on the road says a word about it",
        ][i % 3];
    }
    h.wait(600);
    h.shot("lyrics-two");
    h.demo.lines = one.iter().map(|l| Line { text: format!("{0}, {0}, {0}", l.text), ..*l }).collect();
    h.wait(600);
    h.shot("lyrics-wide");
    h.demo.lines = one;
    h.wait(600);
    h.drag((150.0, 170.0), (150.0, 90.0), 300);
    h.hold(150.0, 90.0, 100);
    h.shot("lyrics-pushed");
    h.tab(0);
    h.demo.status.loud = 22;
    h.wait(200);
    h.shot("volume");
    h.demo.status.loud = 63;
    h.wait(200);
    h.shot("volume-full");
    h.wait(1500);
    h.demo.status.loud = 0;
    h.wait(200);
    h.shot("volume-none");
    h.wait(1500);
    let status = h.demo.status;
    (h.demo.status.battery, h.demo.status.charging) = (1, true);
    (h.demo.status.sleep, h.demo.status.plug) = (Some(90), false);
    h.wait(200);
    h.shot("status-charging");
    h.demo.status = status;
    for (i, n) in notes().into_iter().enumerate() {
        *h.demo.note.borrow_mut() = Some(n);
        h.wait(500);
        h.shot(&format!("note-{i}"));
        h.wait(3000);
    }
    h.demo.settings[Setting::Opening as usize] = 2;
    h.view = View::new(h.files.fonts.clone()).unwrap();
    for (k, ms) in [250, 250, 300, 300, 200].into_iter().enumerate() {
        h.wait(ms);
        h.shot(&format!("opening-{k}"));
    }
}
/// Shelves and the queue
fn shelves(h: &mut Hand) {
    h.press(Keys::X);
    h.press(Keys::A);
    h.wait(1500);
    h.shot("albums");
    h.both_eyes("albums-eyes");
    h.press(Keys::X);
    h.shot("shelves-sheet");
    h.press(Keys::B);
    h.press(Keys::DOWN);
    h.press(Keys::SELECT);
    h.shot("albums-pushed");
    h.pad = (1.0, 0.0);
    h.wait(900);
    h.shot("albums-flying");
    h.pad = (0.0, 0.0);
    h.wait(1500);
    let strip = skin::theme(h.look.theme).places().letters;
    let x = strip.x + strip.w / 2.0;
    h.drag((x, strip.y + 60.0), (x, strip.y + 84.0), 300);
    h.shot("albums-strip");
    h.wait(1500);
    h.shot("albums-far");
    h.shelf(1);
    h.shot("songs");
    h.press(Keys::X);
    h.tap_shelf_choice(8);
    h.shot("picking");
    h.press(Keys::A);
    h.press(Keys::DOWN);
    h.press(Keys::A);
    h.shot("picked");
    h.press(Keys::B);
    h.press(Keys::UP);
    h.times(Keys::DOWN, 1);
    h.press(Keys::SELECT);
    h.shot("songs-pushed");
    h.drag((100.0, 180.0), (100.0, 70.0), 64);
    h.wait(60);
    h.shot("songs-glide");
    h.wait(3000);
    h.drag((x, strip.y + 60.0), (x, strip.y + 84.0), 300);
    h.shot("songs-strip");
    h.shelf(2);
    h.shot("artists");
    h.times(Keys::DOWN, 2);
    h.press(Keys::A);
    h.wait(800);
    h.shot("artist");
    h.shelf(3);
    h.shot("genres");
    h.times(Keys::DOWN, 1);
    h.press(Keys::A);
    h.wait(800);
    h.shot("genre");
    h.shelf(4);
    h.shot("folders");
    h.times(Keys::DOWN, 1);
    h.press(Keys::A);
    h.wait(800);
    h.shot("folder");
    h.shelf(5);
    h.shot("lists");
    h.press(Keys::A);
    h.wait(800);
    h.shot("list");
    h.shelf(6);
    h.shot("stars");
    h.shelf(7);
    h.shot("recent");
    h.tab(2);
    h.wait(500);
    h.shot("queue");
    h.press(Keys::DOWN);
    h.shot("hands-row");
    h.press(Keys::UP);
    let rows = skin::theme(h.look.theme).places().rows[h.look.large as usize];
    let row = skin::theme(h.look.theme).places().row[h.look.large as usize];
    // The third visible row is currently playing and has no handle.
    let handle = (rows.x + rows.w - 14.0, rows.y + row * 3.5);
    h.drag(handle, (handle.0, handle.1 + row * 1.4), 300);
    h.shot("queue-carried");
    h.wait(500);
    h.drag((rows.x + 120.0, handle.1), (rows.x + 70.0, handle.1), 200);
    h.shot("queue-swiped");
    h.drag((rows.x + 70.0, handle.1), (rows.x + 120.0, handle.1), 200);
    h.wait(500);
    let clear = skin::theme(h.look.theme).places().mix.middle();
    h.tap(clear.0, clear.1);
    h.shot("queue-sure");
    h.wait(3500);
    h.demo.status.scan = Some((312, 1204));
    h.demo.stamp += 1;
    h.shelf(1);
    h.shot("songs-scanning");
}
/// Lists and files that the owner changes
fn changing(h: &mut Hand) {
    let p = *skin::theme(h.look.theme).places();
    let (all, mix) = (p.all.middle(), p.mix.middle());
    let (rows, row) = (p.rows[h.look.large as usize], p.row[h.look.large as usize]);
    let line = |i: f32| rows.y + row * (i + 0.5);
    let out = |h: &mut Hand, i: f32, by: f32| h.drag((rows.x + 200.0, line(i)), (rows.x + 200.0 - by, line(i)), 200);
    h.tab(2);
    h.tap(all.0, all.1);
    h.shot("change-queue-name");
    h.press(Keys::A);
    h.shot("change-queue-saved");
    h.shelf(5);
    h.shot("change-lists");
    out(h, 2.0, 60.0);
    h.shot("change-list-pulled");
    out(h, 2.0, 120.0);
    h.wait(300);
    h.shot("change-list-sure");
    h.wait(4000);
    h.tap(rows.x + 60.0, line(0.0));
    h.press(Keys::A);
    h.shot("change-empty");
    h.tap(all.0, all.1);
    h.wait(1000);
    for i in 0..3 {
        h.tap(rows.x + 60.0, line(i as f32));
        h.tap(rows.x + 60.0, line(i as f32));
    }
    h.shot("change-giving");
    h.tap(mix.0, mix.1);
    h.wait(800);
    h.shot("change-list");
    out(h, 1.0, 60.0);
    h.shot("change-list-out");
    h.wait(400);
    h.tap(rows.x + 40.0, p.all.y + 8.0);
    h.shot("change-list-name");
    h.press(Keys::B);
    h.press(Keys::B);
    h.shot("change-list-over");
    h.shelf(4);
    h.times(Keys::DOWN, 1);
    h.press(Keys::A);
    h.wait(800);
    out(h, 2.0, 120.0);
    h.wait(300);
    h.shot("change-file-sure");
    h.tab(0);
    h.tab(0);
    h.small(3);
    h.press(Keys::UP);
    h.press(Keys::A);
    h.press(Keys::UP);
    h.shot("change-info");
    h.press(Keys::A);
    h.shot("change-file-name");
}
/// Search, drawer, settings
fn finding(h: &mut Hand) {
    h.press(Keys::Y);
    h.shot("search");
    if h.look.korean {
        h.type_in("ㅇ");
        h.shot("search-many");
        h.type_in("ㅕㄹㅡㅁㄱㄱㄱㄱ");
        h.shot("search-none");
        h.wipe();
        for (typed, name) in [("ㅍㅏㄷㅗ ㅅㅗㄹㅣ ㅅㅔㅅ", "one"), ("ㅌㅗㅣㄱㅡㄴ", "album"), ("ㅇㅕㄹㅡㅁ", "few")]
        {
            h.wipe();
            h.type_in(typed);
            h.shot(&format!("search-{name}"));
        }
    } else {
        h.type_in("s");
        h.shot("search-many");
        h.type_in("unzzz");
        h.shot("search-none");
        for (typed, name) in [("lighthouse", "one"), ("harbor", "many-more"), ("su", "few")] {
            h.wipe();
            h.type_in(typed);
            h.shot(&format!("search-{name}"));
        }
    }
    h.press(Keys::DOWN);
    h.shot("search-chosen");
    h.key(Key::Shift);
    h.wait(300);
    h.shot("search-shift");
    h.key(Key::Language);
    h.wait(300);
    h.shot("search-other-letters");
    h.key(Key::Language);
    h.key(Key::Go);
    h.wait(500);
    h.shot("answers-below");
    h.tab(3);
    h.wait(1500);
    h.shot("drawer");
    let (x, y) = drawer::HAND.middle();
    h.tap(x, y);
    h.wait(1500);
    h.shot("toy");
    h.tab(4);
    h.press(Keys::B);
    h.tab(4);
    h.wait(300);
    h.demo.reasons = vec![("비 오는 새벽.mp3".into(), 3), ("DRM".into(), 1)];
    for part in 0..4 {
        h.tap(46.0 + 76.0 * part as f32, 44.0);
        h.shot(&format!("settings-{part}"));
        if part == 1 {
            h.times(Keys::DOWN, 2);
            h.press(Keys::A);
            h.shot("settings-guise");
            h.press(Keys::B);
            continue;
        }
        h.drag((100.0, 180.0), (100.0, 60.0), 200);
        h.wait(2000);
        h.shot(&format!("settings-{part}-end"));
        h.drag((100.0, 60.0), (100.0, 190.0), 200);
        h.wait(2000);
        if part == 2 {
            h.times(Keys::DOWN, 4);
            h.press(Keys::A);
            h.shot("duties");
            h.press(Keys::R);
            h.wait(800);
            h.shot("duties-2");
            h.press(Keys::B);
        }
    }
    h.tap(46.0, 44.0);
    let row = skin::theme(h.look.theme).places().row[h.look.large as usize];
    h.tap(250.0, 60.0 + row / 2.0);
    h.wait(300);
    h.shot("themes");
    h.press(Keys::B);
    h.demo.languages = (1..=tongue::ALL.len() as u8).collect();
    h.tap(250.0, 60.0 + row * 1.5);
    h.wait(300);
    h.shot("languages");
}
/// The savers as they come when nobody does anything, and where they are chosen; the water of the sleep timer in the hand
fn resting(h: &mut Hand) {
    if h.wanted.as_ref().is_some_and(|names| names.iter().any(|n| n.starts_with("flap-"))) {
        h.demo.settings[Setting::Dim as usize] = 30;
        h.demo.settings[Setting::Saver as usize] = 1;
        h.demo.state = Playing::Paused;
        h.wait(36_400);
        for (hour, min) in [(1, 23), (4, 56), (7, 38), (19, 9), (11, 11), (13, 31), (21, 14), (23, 59)] {
            (h.demo.status.date.hour, h.demo.status.date.min) = (hour, min);
            h.wait(720);
            h.shot(&format!("flap-{hour:02}{min:02}"));
        }
        (h.demo.status.date.hour, h.demo.status.date.min) = (0, 0);
        for i in 0..=17 {
            h.wait(32);
            h.shot(&format!("flap-turn-{i:02}"));
        }
        h.restart(Demo::new());
    }
    if h.wanted.as_ref().is_some_and(|names| names.iter().any(|n| n.starts_with("drip-"))) {
        // Press no keys through the real idle timeout. No sleep timer is armed.
        h.demo.settings[Setting::Dim as usize] = 30;
        h.demo.settings[Setting::Saver as usize] = 7;
        h.demo.status.sleep = None;
        h.demo.status.after_song = false;
        h.wait(36_400);
        h.shot("drip-plain");
        h.wait(20_130);
        h.shot("drip-later");
        h.demo.status.sleep = Some(37);
        h.wait(1600);
        h.shot("drip-timer");
        h.demo.status.sleep = Some(1);
        h.wait(1550);
        h.demo.status.sleep = None;
        h.wait(8500);
        h.shot("drip-back");
        h.demo.status.after_song = true;
        h.wait(1600);
        h.shot("drip-song");
        h.press(Keys::B);
        h.demo.status.after_song = false;
        h.press(Keys::X);
        h.times(Keys::DOWN, 2);
        h.press(Keys::A);
        h.wait(1200);
        h.shot("drip-sheet");
        h.restart(Demo::new());
    }
    h.demo.settings[Setting::Dim as usize] = 30;
    for (i, name) in ["clock", "song", "analog", "record", "night", "cassette", "water"].iter().enumerate() {
        h.demo.status.sleep = (i == 6).then_some(37);
        h.demo.settings[Setting::Saver as usize] = i as i32 + 1;
        h.wait(30_600);
        h.shot(&format!("rest-{name}-comes"));
        h.wait(6_000);
        h.shot(&format!("rest-{name}"));
        h.press(Keys::B);
    }
    h.press(Keys::X);
    h.times(Keys::DOWN, 2);
    h.press(Keys::A);
    h.shot("rest-sleep");
    h.drag((56.0, 126.0), (56.0, 74.0), 400);
    h.hold(56.0, 74.0, 300);
    h.shot("rest-sleep-held");
    h.wait(1000);
    h.shot("rest-sleep-poured");
    h.press(Keys::B);
    h.press(Keys::B);
    h.tab(4);
    h.times(Keys::DOWN, 7);
    h.press(Keys::A);
    h.shot("rest-choice");
    h.times(Keys::DOWN, 3);
    h.times(Keys::RIGHT, 1);
    h.press(Keys::A);
    h.shot("rest-choice-other");
    // locked in a pocket, and looked at
    (0..70).for_each(|_| h.frame(None, Keys::START));
    h.wait(100);
    h.press(Keys::A);
    h.shot("rest-pocket");
}
/// The longest names, no music, no words
fn edges(h: &mut Hand) {
    let mut d = Demo::new();
    let long: Vec<_> = d.songs.iter().filter(|s| s.name.chars().count() > 40).map(|s| s.name.clone()).collect();
    for (i, s) in d.songs.iter_mut().enumerate() {
        s.name = long[i % long.len()].clone();
        s.artist = "해 질 무렵의 작은 관현악단과 친구들 feat. The Second Floor Ensemble".into();
        s.ms = 6_754_000 + i as u32 * 1000;
    }
    d.lines.iter_mut().zip(long.iter().cycle()).for_each(|(l, s)| l.text = s.clone());
    d.sort();
    h.restart(d);
    h.wait(1500);
    h.shot("long-play");
    h.wait(4000);
    h.shot("long-play-later");
    h.press(Keys::X);
    h.press(Keys::UP);
    h.press(Keys::A);
    h.shot("long-info");
    (0..3).for_each(|_| h.press(Keys::B));
    h.tab(0);
    h.small(2);
    h.wait(500);
    h.shot("long-lyrics");
    h.tab(2);
    h.shot("long-queue");
    h.shelf(0);
    h.shot("long-album");
    h.shelf(1);
    h.press(Keys::DOWN);
    h.shot("long-songs");
    h.wait(2000);
    h.shot("long-songs-run");
    h.shelf(2);
    h.shot("long-artists");
    h.press(Keys::Y);
    h.type_in(if h.look.korean { "ㅇ" } else { "t" });
    h.press(Keys::DOWN);
    h.shot("long-answers");
    h.restart(Demo::empty());
    h.shot("empty-play");
    for (kind, name) in
        ["albums", "songs", "artists", "genres", "folders", "lists", "stars", "recent"].iter().enumerate()
    {
        h.shelf(kind);
        h.shot(&format!("empty-{name}"));
    }
    h.tab(2);
    h.shot("empty-queue");
    h.press(Keys::Y);
    h.shot("empty-search");
    h.demo.status.scan = Some((0, 37));
    h.demo.stamp += 1;
    h.shelf(0);
    h.shot("empty-scanning");
    // a song without words, of an album without a picture
    let mut d = Demo::new();
    (d.lyrics, d.cover) = (false, false);
    let bare = |s: &u32| {
        let album = d.album(d.songs[*s as usize].album);
        album.is_some_and(|a| matches!(a.cover, Cover::None { .. }))
    };
    if let Some(n) = (0..d.songs.len() as u32).find(bare) {
        let at = d.at;
        d.queue[at].song = n;
    }
    h.restart(d);
    h.shot("play-no-cover");
}
/// A card with little on it, and names from elsewhere
fn seldom(h: &mut Hand) {
    let mut d = Demo::new();
    // the third folder is without songs
    d.songs.iter_mut().filter(|s| s.folder == 3).for_each(|s| s.folder = 0);
    h.restart(d);
    h.shelf(4);
    h.times(Keys::DOWN, 3);
    h.press(Keys::A);
    h.wait(800);
    h.shot("seldom-folder");
    h.press(Keys::B);
    h.press(Keys::UP);
    h.press(Keys::A);
    h.wait(800);
    h.times(Keys::UP, 1);
    h.wait(800);
    h.shot("seldom-way-up");
    let names = [
        ("夕暮れのバス停で待っている", "坂道オーケストラ"),
        ("Последний трамвай до моря", "Тихий двор"),
        ("Été sans fin à Besançon", "Les Élèves"),
        ("track07.mp3", ""),
        ("Żółta łódź", "Główny Świat"),
    ];
    let mut d = Demo::new();
    for (s, (name, artist)) in d.songs.iter_mut().zip(names.iter().cycle()) {
        (s.name, s.artist) = (name.to_string(), artist.to_string());
    }
    d.sort();
    h.restart(d);
    h.shot("seldom-play");
    h.shelf(1);
    h.shot("seldom-songs");
    h.tab(2);
    h.shot("seldom-queue");
    // one song and nothing after it, the battery empty, the slider at zero
    let mut d = Demo::new();
    d.queue.truncate(1);
    d.at = 0;
    (d.status.battery, d.status.plug, d.status.loud) = (0, false, 0);
    h.restart(d);
    h.shot("seldom-one");
    h.tab(2);
    h.shot("seldom-one-queue");
}
/// The scene of the song that plays, eight pictures a second, then after a pause
fn moving(h: &mut Hand) {
    h.wait(1000);
    for i in 0..9 {
        h.shot(&format!("moving-{i}"));
        (0..8).for_each(|_| h.frame(None, Keys(0)));
    }
    h.press(Keys::A);
    h.shot("moving-stops");
    h.wait(3000);
    h.shot("moving-rest");
    h.wait(3000);
    h.shot("moving-rest-later");
}
fn pen<'a>(list: &'a mut List, letters: &'a mut Type, m: &'a Moment<'a>, look: Look) -> Pen<'a> {
    Pen {
        list,
        letters,
        words: look.words(),
        m,
        large: look.large,
        page: Page::Settings,
        shelf: Shelf::Albums,
        index: 0,
        run: 0.0,
        twin: ("", 0),
        clip: None,
        wait: ft_view::kit::STILL,
        end: None,
        naming: false,
        keys: ft_view::keys::Face::LATIN,
    }
}
/// The page of the sliders below and the meter above, as `at` lays them out: in use, then switched off and silent
fn meters(h: &mut Hand) {
    for (name, on) in [("meters", true), ("meters-off", false)] {
        let d = &h.demo;
        let mut letters = Type::new();
        for (f, data) in [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen].into_iter().zip(&h.files.fonts) {
            letters.add(f, data.clone()).unwrap();
        }
        letters.begin();
        let words = h.look.words();
        let (mut theme, now, m) =
            (skin::theme(h.look.theme), d.now(), Moment { model: d, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 });
        let (mut above, mut below) = (List::default(), List::default());
        let (rest, held) = (Feel::default(), Feel { down: true, chosen: true, t: 1.0, ..Feel::default() });
        let feel: [Feel; 10] = std::array::from_fn(|i| if on && i == 4 { held } else { rest });
        let gains = if on { [8, 6, 2, -3, -6, -2, 3, 9, 14, 24] } else { [0; 10] };
        let names = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
        let mut p = pen(&mut below, &mut letters, &m, h.look);
        theme.ground(&mut p, Page::Settings);
        theme.tabs(
            &mut p,
            [words.play, words.shelf, words.queue, words.drawer, words.settings],
            4,
            std::array::from_fn(|i| Feel { on: i == 4, ..rest }),
        );
        let r = Rect::new(10.0, 32.0, 300.0, 24.0);
        theme.setting(&mut p, r, words.eq, &[words.off, words.on], on as usize, &[rest; 2]);
        theme.equalizer(&mut p, &at::EQ, &gains, &names, &feel, on);
        theme.mini(&mut p, &now, rest);
        let curve = |f: f32, g: f32| -> [u8; 96] {
            let v = |i: f32| 128.0 + 70.0 * (i * f).sin() + 45.0 * (i * g + 1.0).sin();
            std::array::from_fn(|i| if on { v(i as f32) as u8 } else { 128 })
        };
        let bands: [u8; 24] =
            std::array::from_fn(
                |i| {
                    if on {
                        (215.0 - 5.0 * i as f32 + 40.0 * (i as f32 * 1.9).sin()) as u8
                    } else {
                        0
                    }
                },
            );
        let peaks = bands.map(|b| if on { b.saturating_add(26) } else { 0 });
        let mut p = pen(&mut above, &mut letters, &m, h.look);
        let levels = if on { [236, 180] } else { [0; 2] };
        theme.spectrum(&mut p, at::SPECTRUM, &curve(0.35, 0.93), &curve(0.31, 1.1), &bands, &peaks, levels);
        theme.status(&mut p, &d.status());
        letters.uploads().iter().for_each(|u| h.chip.upload(u));
        (h.view.top, h.view.bottom) = (above, below);
        h.shot(name);
    }
}
/// Around the wheel, so many steps of it in so many milliseconds; the finger stays there
fn turn(h: &mut Hand, steps: f32, ms: u32) {
    let ((x, y), _, _) = at::WHEEL;
    let n = (ms / 16) as i32;
    (0..=n).for_each(|i| {
        let a = 0.9 + steps * std::f32::consts::TAU / 21.0 * i as f32 / n as f32;
        h.frame(Some((x + 58.0 * a.sin(), y - 58.0 * a.cos())), Keys(0));
    });
}
/// By letter and digit
fn numbers(h: &mut Hand) {
    h.restart(Demo::large(120));
    h.shelf(1);
    h.wait(500);
    let number = |theme: i32, large: bool| {
        let p = *skin::theme(theme).places();
        (p.rows[large as usize].x + 12.0, p.rows[large as usize].y + 12.0)
    };
    let (x, y) = number(h.look.theme, h.look.large);
    h.shot("numbers");
    h.tap(x, y);
    h.shot("numbers-letters");
    h.times(Keys::RIGHT, 3);
    h.shot("numbers-few");
    h.times(Keys::LEFT, 3);
    // the second key of the first line, as `dial::Dial` lays them
    let r = skin::theme(h.look.theme).places().rows[h.look.large as usize];
    h.hold(r.x + r.w * 0.25, r.y + r.h * 0.25, 80);
    h.shot("numbers-down");
    h.wait(300);
    h.shot("numbers-digits");
    h.tap(r.x + r.w * 0.5, r.y + r.h * 0.75);
    h.wait(800);
    h.shot("numbers-chosen");
}
/// The last line of the kinds of lists, from the play page
fn to_wheel(h: &mut Hand) {
    h.press(Keys::B);
    h.press(Keys::X);
    h.press(Keys::UP);
    h.press(Keys::A);
}
/// The way through the lists that only some themes have
fn ways(h: &mut Hand) {
    match skin::theme(h.look.theme).way() {
        Way::Plain => return,
        Way::Wheel => {}
        Way::Jukebox => return numbers(h),
    }
    to_wheel(h);
    h.times(Keys::B, 2);
    h.wait(1000);
    h.shot("wheel-kinds");
    turn(h, 1.2, 300);
    h.wait(500);
    h.press(Keys::A);
    turn(h, 5.2, 700);
    h.shot("wheel-turns");
    h.wait(300);
    h.hold(160.0, 172.0, 80);
    h.shot("wheel-down");
    h.wait(300);
    h.press(Keys::X);
    h.shot("wheel-shelves");
    h.press(Keys::B);
    h.press(Keys::A);
    h.demo.state = Playing::Yes;
    h.wait(200);
    h.press(Keys::A);
    turn(h, 9.2, 900);
    h.shot("wheel-seek");
    h.restart(Demo::large(3000));
    to_wheel(h);
    h.press(Keys::X);
    h.press(Keys::DOWN);
    h.press(Keys::A);
    turn(h, 40.0, 900);
    h.shot("wheel-letter");
    h.restart(Demo::empty());
    to_wheel(h);
    h.wait(500);
    h.shot("wheel-empty");
}
const WALKS: [fn(&mut Hand); 11] =
    [playing, notes_on_it, shelves, changing, finding, edges, seldom, resting, moving, meters, ways];

/// What is seen first, twelve to a sheet
const PARTS: [(&str, &str); 5] = [
    (
        "lower",
        "play/l play-seek/l menu/l songs/l search-shift/l queue/l settings-0/l eq/l lyrics/l empty-songs/l \
         folders/l note-0/l",
    ),
    (
        "lists",
        "albums/l albums-pushed/l songs-pushed/l songs-strip/l artists/l shelves-sheet/l stars/l queue-carried/l \
         queue-swiped/l meters/l long-songs-run/l large:songs-pushed/l",
    ),
    (
        "upper",
        "play/u long-play-later/u play-no-cover/u empty-play/u albums/u songs/u lyrics/u meters/u search-many/u \
         search-few/u search-one/u search-none/u",
    ),
    (
        "states",
        "play-down/l play-paused/l play-ab-sleep/l empty-play/l empty-queue/l queue-sure/l long-play/l \
         settings-3-end/l large:settings-0/l en-large:settings-1/l en-large:queue/l en:menu/l long-lyrics/u volume/u \
         status-charging/u songs-scanning/u long-album/u long-artists/u long-answers/u en:search-few/u en:play/u \
         folder/u empty-albums/u empty-scanning/u",
    ),
    (
        "moving",
        "moving-0/u moving-1/u moving-2/u moving-3/u moving-4/u moving-5/u moving-6/u moving-7/u moving-8/u \
         moving-stops/u moving-rest/u moving-rest-later/u",
    ),
];

/// Letters for the names over the pictures
struct Titles {
    chip: Chip,
    letters: Type,
}
impl Titles {
    fn new(files: &Files) -> Titles {
        let mut letters = Type::new();
        letters.add(Font::Small, files.fonts[0].clone()).unwrap();
        Titles { chip: Chip::new(), letters }
    }
    fn over(&mut self, name: &str, w: usize, i: Image) -> Image {
        let mut l = List::default();
        l.clear(Rgba::hex(0x303038));
        self.letters.begin();
        self.letters.draw(&mut l, Font::Small, 4.0, 1.0, Rgba::WHITE, name);
        self.letters.uploads().iter().for_each(|u| self.chip.upload(u));
        Image::below(&[self.chip.draw(&l, w, 13, 0.0), i], 0)
    }
    /// Twelve to a sheet, four in a row
    fn sheets(&mut self, all: Vec<(String, Image)>, to: &Path, name: &str) {
        let count = all.len().div_ceil(12);
        let mut all = all.into_iter().peekable();
        for n in 1..=count {
            let mut rows = vec![];
            while rows.len() < 3 && all.peek().is_some() {
                let row: Vec<_> = all.by_ref().take(4).map(|(n, i)| self.over(&n, i.w, i)).collect();
                rows.push(Image::beside(&row, 0));
            }
            let file = to.join(if count > 1 { format!("{name}-{n}.png") } else { format!("{name}.png") });
            Image::below(&rows, 0).save_png(&file).unwrap();
            println!("shots/tour/{}", file.file_name().unwrap().display());
        }
    }
}
fn number(id: &str) -> i32 {
    match id {
        "shop" => skin::SHOP,
        "lagoon" => skin::LAGOON,
        "book" => skin::BOOK,
        _ => themes::FIRST + themes::ALL.iter().position(|t| t.id == id).expect("no such theme") as i32,
    }
}
fn id(n: i32) -> &'static str {
    match n {
        skin::SHOP => "shop",
        skin::LAGOON => "lagoon",
        skin::BOOK => "book",
        _ => themes::ALL[(n - themes::FIRST) as usize].id,
    }
}
/// `en:play/l` as look, name and screen (0 upper, 1 lower)
fn screen(s: &str) -> (usize, &str, usize) {
    let (look, rest) = s.split_once(':').unwrap_or(("ko", s));
    let look = LOOKS.iter().position(|l| *l == look).expect("ko, en, large or en-large before the colon");
    let (name, side) = rest.rsplit_once('/').unwrap_or((rest, "l"));
    (look, name, (side != "u") as usize)
}
/// Walks through everything until all these states were seen; `None`: every state there is. One answer for each look.
fn walk(files: &Files, theme: i32, wanted: Option<&[(usize, String)]>) -> Vec<(Vec<Shot>, Most)> {
    let mut jobs = vec![];
    for look in (0..LOOKS.len()).filter(|look| longest().is_none() || look & 1 == 1) {
        let names = wanted.map(|w| w.iter().filter(|w| w.0 == look).map(|w| w.1.clone()).collect::<Vec<_>>());
        if names.as_ref().is_none_or(|n| !n.is_empty()) {
            jobs.extend(WALKS.map(|walk| (look, names.clone(), walk)));
        }
    }
    let done: Vec<_> = jobs.iter().map(|_| Mutex::new((vec![], Most::default()))).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()).min(jobs.len()) {
            s.spawn(|| loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                let Some((look, names, walk)) = jobs.get(n) else { break };
                let look = Look { theme, korean: look & 1 == 0, large: look & 2 > 0 };
                let mut h = Hand::new(files, look, names.clone());
                walk(&mut h);
                *done[n].lock().unwrap() = (h.shots, h.most);
            });
        }
    });
    let mut out: Vec<_> = LOOKS.iter().map(|_| (vec![], Most::default())).collect();
    for ((look, ..), d) in jobs.iter().zip(done) {
        let (shots, most) = d.into_inner().unwrap();
        out[*look].0.extend(shots);
        out[*look].1 .0.iter_mut().zip(most.0).filter(|(a, b)| b.0 > a.0).for_each(|(a, b)| *a = b);
    }
    out
}
/// These screens, in this order
fn take(files: &Files, theme: i32, screens: &[&str]) -> (Vec<(String, Image)>, Most) {
    let wanted: Vec<_> = screens.iter().map(|s| screen(s)).map(|(l, n, _)| (l, n.to_string())).collect();
    let mut seen = walk(files, theme, Some(&wanted));
    let mut most = Most::default();
    for (_, m) in &seen {
        most.0.iter_mut().zip(&m.0).filter(|(a, b)| b.0 > a.0).for_each(|(a, b)| *a = b.clone());
    }
    let mut out = vec![];
    for s in screens {
        let (look, name, side) = screen(s);
        match seen[look].0.iter_mut().find(|s| s.name == name) {
            Some(shot) => out.push((s.to_string(), shot.screens[side].clone())),
            None => println!("no state {s}; the names are those on the sheets of `all`"),
        }
    }
    (out, most)
}
/// What the console has to do at most, and where that is more than a theme may ask for
fn tell(theme: i32, most: &Most) {
    for (i, (side, limits)) in [("above", [2500.0, 60.0, 3.0]), ("below", [2500.0, 40.0, 2.5])].into_iter().enumerate()
    {
        let one = |k: usize| {
            let (value, state) = &most.0[3 * i + k];
            // these belong to all themes together
            let shared = ["opening", "drawer", "toy", "rest"].iter().any(|s| state.starts_with(s));
            let much = if *value > limits[k] && !shared { ", TOO MUCH" } else { "" };
            format!("{value:.1} {} ({state}{much})", ["triangles", "orders", "screens"][k])
        };
        println!("{} {side}: at most {}, {}, {}", id(theme), one(0), one(1), one(2));
    }
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    themes::show_drafts();
    let (chosen, parts) = match args[..] {
        [] | ["offers"] => (skin::offers().iter().map(|o| o.0).filter(|n| *n < themes::FIRST).collect(), &["all"][..]),
        [ids] => (ids.split(',').map(number).collect::<Vec<_>>(), &["all"][..]),
        [ids, ..] => (ids.split(',').map(number).collect(), &args[1..]),
    };
    let files = Files::read();
    let out = files.root.join("shots/tour");
    std::fs::create_dir_all(&out).unwrap();
    let mut titles = Titles::new(&files);
    for theme in chosen {
        if parts[0] == "zoom" {
            let places: Vec<_> = parts[1..].chunks_exact(5).collect();
            let (seen, _) = take(&files, theme, &places.iter().map(|p| p[0]).collect::<Vec<_>>());
            let one = |((name, i), p): ((String, Image), &&[&str])| {
                let n: Vec<usize> = p[1..].iter().map(|n| n.parse().expect("x y w h in points")).collect();
                let (x, y) = (n[0].min(i.w - 1), n[1].min(i.h - 1));
                let (w, h) = (n[2].clamp(1, i.w - x), n[3].clamp(1, i.h - y));
                let rgb = (0..w * h).flat_map(|k| i.at(x + k % w, y + k / w)).collect();
                titles.over(&name, 4 * w, Image { w, h, rgb }.zoom(4))
            };
            let all: Vec<_> = seen.into_iter().zip(&places).map(one).collect();
            let file = out.join(format!("{}-zoom.png", id(theme)));
            Image::beside(&all, 8).save_png(&file).unwrap();
            println!("shots/tour/{}-zoom.png", id(theme));
            continue;
        }
        if parts[0] == "lost" {
            walk(&files, theme, None);
            continue;
        }
        if parts[0] == "sums" {
            for (look, (shots, most)) in LOOKS.iter().zip(walk(&files, theme, None)) {
                if parts.len() > 1 && !parts.contains(look) {
                    continue;
                }
                tell(theme, &most);
                for s in shots.iter() {
                    for (i, side) in s.screens.iter().zip(["u", "l"]) {
                        let sum = i
                            .rgb
                            .iter()
                            .fold(0xcbf29ce484222325u64, |n, b| (n ^ *b as u64).wrapping_mul(0x100000001b3));
                        println!("{}\t{look}:{}/{side}\t{sum:016x}", id(theme), s.name);
                    }
                }
            }
            continue;
        }
        if parts[0] == "one" {
            for (name, i) in take(&files, theme, &parts[1..]).0 {
                let file = format!("{}-{}.png", id(theme), name.replace([':', '/'], "-"));
                i.save_png(&out.join(&file)).unwrap();
                println!("shots/tour/{file}");
            }
            continue;
        }
        for part in parts {
            if *part == "all" {
                let mut most = Most::default();
                for (look, (shots, m)) in LOOKS.iter().zip(walk(&files, theme, None)) {
                    most.0.iter_mut().zip(m.0).filter(|(a, b)| b.0 > a.0).for_each(|(a, b)| *a = b);
                    for (side, letter) in ["u", "l"].into_iter().enumerate() {
                        let all = shots.iter().map(|s| (format!("{}/{letter}", s.name), s.screens[side].clone()));
                        titles.sheets(all.collect(), &out, &format!("{}-{look}-{letter}", id(theme)));
                    }
                }
                tell(theme, &most);
                continue;
            }
            let Some(found) = PARTS.iter().find(|p| p.0 == *part) else {
                let seen = walk(&files, theme, Some(&[(0, format!("{part}*"))])).swap_remove(0).0;
                for (side, letter) in ["u", "l"].into_iter().enumerate() {
                    let all = seen.iter().map(|s| (format!("{}/{letter}", s.name), s.screens[side].clone()));
                    titles.sheets(all.collect(), &out, &format!("{}-{part}-{letter}", id(theme)));
                }
                continue;
            };
            let screens: Vec<_> = found.1.split_whitespace().collect();
            let (seen, most) = take(&files, theme, &screens);
            if *part == "moving" {
                let n = seen.len();
                let same = n > 1 && seen[n - 1].1.rgb == seen[n - 2].1.rgb;
                println!("at rest nothing moves: {}", if same { "yes" } else { "NO" });
            }
            // sheets hold screens of one width
            let (low, up): (Vec<_>, Vec<_>) = seen.into_iter().partition(|s| s.1.w == 320);
            let both = !low.is_empty() && !up.is_empty();
            for (all, side) in [(low, "-l"), (up, "-u")].into_iter().filter(|a| !a.0.is_empty()) {
                titles.sheets(all, &out, &format!("{}-{part}{}", id(theme), if both { side } else { "" }));
            }
            tell(theme, &most);
        }
    }
}
