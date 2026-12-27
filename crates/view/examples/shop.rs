// SPDX-License-Identifier: MIT
//! Every page and state of the theme Record Shop as pictures in shots/shop/:
//!     cargo run -p ft-view --example shop [part of a name]
use ft_draw::{Group, List, Rect, Rgba, Tex, Type};
use ft_soft::{Chip, Image, Level, Pic};
use ft_view::{
    art,
    demo::Demo,
    kit,
    model::*,
    scene::{crates::Crates, shop::Shop, Moment},
    skin::{at, Feel, KeyKind, Page, Pen, Push, Sign, Theme},
    words::{words, Words},
};
use std::path::{Path, PathBuf};

struct Stage {
    out: PathBuf,
    only: String,
    chip: Chip,
    letters: Type,
    shop: Shop,
}
/// One picture's own choices
#[derive(Clone, Copy)]
struct Look {
    korean: bool,
    large: bool,
    page: Page,
    shelf: Shelf,
}
const PLAIN: Look = Look { korean: true, large: false, page: Page::Play, shelf: Shelf::Album(24) };
const UP: Feel = Feel { down: false, on: false, chosen: false, off: false, t: 0.0 };
const DOWN: Feel = Feel { down: true, ..UP };
const ON: Feel = Feel { on: true, ..UP };
const OFF: Feel = Feel { off: true, ..UP };
const CHOSEN: Feel = Feel { chosen: true, t: 1.0, ..UP };

impl Stage {
    fn new() -> Stage {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut letters = Type::new();
        for (f, n) in
            [ft_draw::Font::Small, ft_draw::Font::Body, ft_draw::Font::Bold, ft_draw::Font::Title, ft_draw::Font::Pen]
                .into_iter()
                .zip(["small", "body", "bold", "title", "pen"])
        {
            letters.add(f, std::fs::read(root.join(format!("assets/fonts/{n}.ftf"))).unwrap()).unwrap();
        }
        let mut chip = Chip::new();
        for (g, name) in art::GROUPS.iter().enumerate() {
            if let Ok(d) = std::fs::read(root.join(format!("assets/{name}.ftg"))) {
                chip.load(g as u16, &Group::parse(d).unwrap());
            }
        }
        // The cover of the song that plays is twice as large as the small ones
        let small = Group::parse(std::fs::read(root.join("assets/demo.ftg")).unwrap()).unwrap();
        let bus = Pic::read(&small.entries[0], small.bytes(&small.entries[0]));
        let points = (0..256 * 256).map(|i| bus.at((i % 256) * 128 + 64, (i / 256) * 128 + 64, 0)).collect();
        chip.set(Tex::COVER, Pic { levels: vec![Level { w: 256, h: 256, points }], ..bus });
        let out = root.join("shots/shop");
        std::fs::create_dir_all(&out).unwrap();
        Stage { out, only: std::env::args().nth(1).unwrap_or_default(), chip, letters, shop: Shop::new() }
    }
    fn save(&self, name: &str, i: &Image) {
        i.save_png(&self.out.join(format!("{name}.png"))).unwrap();
    }
    fn wanted(&self, name: &str) -> bool {
        name.contains(&self.only)
    }
    fn picture(&mut self, name: &str, l: &List, w: usize) -> Image {
        for u in self.letters.uploads() {
            self.chip.upload(&u);
        }
        assert!(self.chip.missing(l).is_empty(), "{name}: {:?}", self.chip.missing(l));
        let n = self.chip.count(l);
        println!(
            "{name:24} {:5} triangles {:3} orders {:.2} screens",
            n.triangles,
            n.orders,
            n.points as f32 / (w * 240) as f32
        );
        self.chip.draw(l, w, 240, 0.0)
    }
    /// The boxes of the shop as `scene::crates` shows them in this dress
    fn boxes(&mut self, d: &Demo) {
        if !self.wanted("top-boxes") {
            return;
        }
        let mut boxes = Crates::new();
        let mut m = Moment { model: d, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        boxes.step(&m);
        boxes.go(ft_view::demo::HOME);
        for _ in 0..240 {
            m.time += 1.0 / 60.0;
            boxes.step(&m);
        }
        let mut l = List::default();
        l.clear(Rgba::BLACK);
        self.letters.begin();
        boxes.draw(&m, self.shop.dress(), &mut l, &mut self.letters);
        let i = self.picture("top-boxes", &l, 400);
        self.save("top-boxes", &i);
        let eyes = self.chip.eyes(&l, 400, 240, 1.0);
        self.save("top-boxes-eyes", &Image::beside(&eyes, 6));
    }
    /// The lower screen, or the letters and cards of the upper one (`w` 400)
    fn draw(&mut self, name: &str, d: &Demo, k: Look, w: usize, f: impl FnOnce(&mut Shop, &mut Pen)) -> Option<Image> {
        if !self.wanted(name) {
            return None;
        }
        let m = Moment { model: d, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut l = List::default();
        l.clear(Rgba::BLACK);
        self.letters.begin();
        let words: &'static Words = words(if k.korean { 1 } else { 2 });
        let mut p = Pen {
            list: &mut l,
            letters: &mut self.letters,
            words,
            m: &m,
            large: k.large,
            page: k.page,
            shelf: k.shelf,
            index: 0,
            run: 0.0,
            clip: None,
            end: None,
            naming: false,
            keys: ft_view::keys::Face::LATIN,
            twin: ("", 0),
            wait: ft_view::kit::STILL,
        };
        f(&mut self.shop, &mut p);
        let i = self.picture(name, &l, w);
        self.save(name, &i);
        Some(i)
    }
    /// The play page above after `seconds`
    fn scene(&mut self, name: &str, d: &Demo, shop: &mut Shop, seconds: f32, tilt: f32) -> Option<Image> {
        if !self.wanted(name) {
            return None;
        }
        let mut m = Moment { model: d, dt: 1.0 / 60.0, time: 0.0, tilt: (tilt, 0.0), depth: 1.0 };
        for _ in 0..(seconds * 60.0) as u32 {
            shop.scene().step(&m);
        }
        m.dt = 0.0;
        let mut l = List::default();
        l.clear(Rgba::BLACK);
        self.letters.begin();
        shop.scene().draw(&m, &mut l, &mut self.letters);
        let words = d.words();
        let mut p = Pen {
            list: &mut l,
            letters: &mut self.letters,
            words,
            m: &m,
            large: false,
            page: Page::Play,
            shelf: Shelf::Albums,
            index: 0,
            run: 0.0,
            clip: None,
            end: None,
            naming: false,
            keys: ft_view::keys::Face::LATIN,
            twin: ("", 0),
            wait: ft_view::kit::STILL,
        };
        shop.status(&mut p, &d.status);
        let i = self.picture(name, &l, 400);
        self.save(name, &i);
        let eyes = self.chip.eyes(&l, 400, 240, 1.0);
        self.save(&format!("{name}-eyes"), &Image::beside(&eyes, 6));
        Some(i)
    }
}

fn tabs(s: &mut Shop, p: &mut Pen, now: usize, down: Option<usize>) {
    let w = p.words;
    let mut f = [UP; 5];
    if let Some(i) = down {
        f[i] = DOWN;
    }
    s.tabs(p, [w.play, w.shelf, w.queue, w.drawer, w.settings], now, f);
}
fn play(s: &mut Shop, p: &mut Pen, d: &Demo, grab: Option<f32>, feel: [Feel; 3], small: [Feel; 4], tab: Option<usize>) {
    let w = p.words;
    s.ground(p, Page::Play);
    tabs(s, p, 0, tab);
    let mut now = d.now();
    if now.state == Playing::Nothing {
        now.title = w.not_playing;
    }
    s.track(p, &now, grab, if now.starred { ON } else { UP });
    s.transport(p, if d.state == Playing::Yes { Sign::Pause } else { Sign::Play }, feel);
    let names = [w.repeat, w.shuffle, w.lyrics, w.menu];
    let values = [Some(w.repeats[small[0].on as usize]), Some(if small[1].on { w.on } else { w.off }), None, None];
    for i in 0..4 {
        s.small(p, at::SMALL[i], names[i], values[i], small[i]);
    }
}
/// A list as the screens lay it out, from row `top`, with one row chosen
fn list(s: &mut Shop, p: &mut Pen, d: &Demo, tab: usize, top: u32, chosen: u32, pushed: Feel, off: f32) {
    let page = p.page;
    s.ground(p, page);
    tabs(s, p, tab, None);
    let (name, note, ms) = d.title(p.shelf);
    let n = d.rows(p.shelf);
    let kind = [Shelf::Albums, Shelf::Songs, Shelf::Artists, Shelf::Genres, Shelf::Folder(0), Shelf::Lists]
        .iter()
        .position(|&k| k == p.shelf);
    let note = match kind {
        Some(0 | 2..) => n.to_string(),
        _ if note.is_empty() => p.words.about(n, ms),
        _ => note.to_string(),
    };
    let name = match kind {
        _ if page == Page::Queue => p.words.queue,
        _ if p.shelf == Shelf::Found => d.typed(),
        Some(k) => p.words.kinds[k],
        _ => name,
    };
    s.head(p, name, &note, (page == Page::Shelf).then_some([UP; 2]));
    if page == Page::Queue {
        s.button(p, Rect { x: 236.0, w: 58.0, ..s.places().mix }, p.words.clear, UP);
    }
    let k = p.large as usize;
    let places = *s.places();
    let mut field = places.rows[k];
    let heads = d.heads(p.shelf);
    let strip = !heads.is_empty();
    if strip {
        field.w = places.letters.x - 2.0 - field.x;
    }
    p.list.clip(Some(field));
    p.clip = Some(field);
    let high = places.row[k];
    for i in top..(top + (field.h / high) as u32 + 1).min(n) {
        let r = Rect::new(field.x, field.y + (i - top) as f32 * high - off, field.w, high);
        let mut row = d.row(p.shelf, i).unwrap();
        // two of the songs are in, when a page of the drawer wants some
        row.pushed |= p.words.push == ft_view::words::giving(p.words).push && matches!(i - top, 0 | 3);
        p.index = i;
        let on = i == chosen;
        let mut push = places.push[k];
        push.x = push.x.min(field.w - push.w - 2.0);
        let push = (on && page != Page::Queue && matches!(row.kind, Kind::Song(_)))
            .then_some(Push { at: push.moved(r.x, r.y), feel: pushed });
        s.row(p, r, &row, if on { CHOSEN } else { UP }, push);
    }
    p.list.clip(None);
    p.clip = None;
    if strip {
        let l: Vec<&str> = kit::marks(places.letters.h, heads).collect();
        s.letters(p, &l, Some(0), UP);
    }
    s.mini(p, &d.now(), UP);
}

fn main() {
    let mut s = Stage::new();
    let d = Demo::new();
    let english = |k: Look| Look { korean: false, ..k };
    let large = |k: Look| Look { large: true, ..k };

    // The play page above
    let mut shop = Shop::new();
    s.scene("top-play", &d, &mut shop, 0.7, 0.0);
    let mut row = Vec::new();
    for i in 0..12 {
        if let Some(im) = s.scene(&format!("top-turn-{i:02}"), &d, &mut shop, 0.0501, 0.0) {
            row.push(im);
        }
    }
    if row.len() == 12 {
        s.save("top-turning", &Image::below(&row.chunks(4).map(|r| Image::beside(r, 4)).collect::<Vec<_>>(), 4));
    }
    let mut e = Demo::new();
    e.state = Playing::Paused;
    e.cover = false;
    e.ms = 180_000;
    e.time = 180.0;
    e.settings[Setting::Language as usize] = 2;
    s.scene("top-paused", &e, &mut shop, 2.0, 0.6);
    // songs without a cover, with a long title
    let long = (0..e.queue.len()).max_by_key(|&i| e.songs[e.queue[i].song as usize].name.len()).unwrap();
    e.at = long;
    e.state = Playing::Yes;
    e.ms = 3000;
    s.scene("top-long", &e, &mut shop, 3.0, 0.0);
    // sleeves of the shop, a short name, and the longest of all
    let paper = |c: Cover| matches!(c, Cover::None { .. });
    let long = (0..d.songs.len() as u32).max_by_key(|&i| d.songs[i as usize].name.chars().count()).unwrap();
    let bare: Vec<u32> = (0..d.songs.len() as u32)
        .filter(|&i| d.album(d.songs[i as usize].album).is_some_and(|a| paper(a.cover)))
        .collect();
    for (name, song) in [("top-paper", bare[0]), ("top-paper-2", bare[bare.len() - 1]), ("top-longest", long)] {
        let mut e = Demo::new();
        e.queue[e.at].song = song;
        e.ms = 60_000;
        s.scene(name, &e, &mut Shop::new(), 2.0, -0.6);
    }
    s.boxes(&d);
    s.scene("top-empty", &Demo::empty(), &mut Shop::new(), 1.0, 0.0);

    // The play page below
    let on = Feel { on: true, ..UP };
    s.draw("play", &d, PLAIN, 320, |s, p| play(s, p, &d, None, [UP; 3], [UP; 4], None));
    s.draw("play-down", &d, PLAIN, 320, |s, p| {
        play(s, p, &d, Some(0.72), [DOWN, UP, UP], [on, DOWN, OFF, UP], Some(2))
    });
    s.draw("play-en", &e, english(PLAIN), 320, |s, p| play(s, p, &e, None, [UP, DOWN, OFF], [on, on, UP, DOWN], None));
    let none = Demo::empty();
    s.draw("play-none", &none, PLAIN, 320, |s, p| play(s, p, &none, None, [OFF; 3], [UP, UP, OFF, UP], None));

    // Lists
    let shelf = |x| Look { page: Page::Shelf, shelf: x, ..PLAIN };
    s.draw("list", &d, shelf(Shelf::Album(24)), 320, |s, p| list(s, p, &d, 1, 0, 1, UP, 0.0));
    s.draw("list-in", &d, shelf(Shelf::Album(24)), 320, |s, p| list(s, p, &d, 1, 6, 8, ON, 0.0));
    s.draw("list-large", &d, large(shelf(Shelf::Album(24))), 320, |s, p| list(s, p, &d, 1, 0, 1, UP, 0.0));
    s.draw("list-large-in", &d, large(english(shelf(Shelf::Album(32)))), 320, |s, p| list(s, p, &d, 1, 2, 4, ON, 0.0));
    s.draw("songs", &d, shelf(Shelf::Songs), 320, |s, p| list(s, p, &d, 1, 30, 32, UP, 11.0));
    s.draw("artists", &d, shelf(Shelf::Artists), 320, |s, p| list(s, p, &d, 1, 0, 2, UP, 0.0));
    s.draw("given", &d, shelf(Shelf::Songs), 320, |s, p| {
        p.words = ft_view::words::giving(p.words);
        list(s, p, &d, 1, 20, 23, Feel { on: true, ..UP }, 0.0)
    });
    s.draw("albums", &d, shelf(Shelf::Albums), 320, |s, p| list(s, p, &d, 1, 22, 24, UP, 0.0));
    s.draw("albums-large", &d, large(english(shelf(Shelf::Albums))), 320, |s, p| list(s, p, &d, 1, 30, 32, UP, 0.0));
    s.draw("lists", &d, shelf(Shelf::Lists), 320, |s, p| list(s, p, &d, 1, 0, 1, UP, 0.0));
    let queue = Look { page: Page::Queue, shelf: Shelf::Queue, ..PLAIN };
    s.draw("queue", &d, queue, 320, |s, p| list(s, p, &d, 2, 1, 4, UP, 0.0));
    s.draw("queue-large", &d, large(english(queue)), 320, |s, p| list(s, p, &d, 2, 1, 2, UP, 0.0));
    let empty = |s: &mut Shop, p: &mut Pen, tab: usize, text: &str, note: &str| {
        let page = p.page;
        s.ground(p, page);
        tabs(s, p, tab, None);
        s.empty(p, text, note);
        s.mini(p, &none.now(), OFF);
    };
    s.draw("empty", &none, shelf(Shelf::Songs), 320, |s, p| empty(s, p, 1, p.words.no_music, ft_view::words::FORMATS));
    s.draw("empty-queue", &none, english(queue), 320, |s, p| empty(s, p, 2, p.words.no_queue, ""));

    // The search
    let keys = Look { page: Page::Search, shelf: Shelf::Found, ..PLAIN };
    for (name, text, k, down) in [
        ("keys", "ㅂㅅ", keys, None),
        ("keys-en", "the long way home from the coast with you", english(keys), Some(12)),
        ("keys-none", "", keys, Some(30)),
    ] {
        let mut f = Demo::new();
        f.search(text);
        s.draw(name, &f, k, 320, |s, p| {
            s.ground(p, Page::Search);
            tabs(s, p, 1, None);
            s.typed(p, text, p.words.korean, true);
            let mut b = ft_view::keys::Keyboard::new(!p.words.korean as usize);
            b.text = text.into();
            for (i, (key, at)) in b.face().places().enumerate() {
                let kind = ft_view::keys::Keyboard::kind(key);
                let mut feel = if Some(i) == down { DOWN } else { UP };
                if kind == KeyKind::Mode && i == 26 && down.is_some() {
                    (feel.on, feel.chosen) = (true, true);
                }
                s.key(p, at, b.name(key, p.words), kind, feel);
                if let Some(d) = b.face().held(key) {
                    s.digit(p, at, d);
                }
            }
            s.mini(p, &f.now(), UP);
        });
        s.draw(&format!("top-{name}"), &f, k, 400, |s, p| answers(s, p, &f, text));
    }
    for (name, text) in [("one", "로켓과"), ("two", "우체"), ("few", "약국"), ("nothing", "없는 노래")] {
        let mut f = Demo::new();
        f.search(text);
        let n = f.rows(Shelf::Found);
        let f2 = f;
        s.draw(&format!("top-found-{name}-{n}"), &f2, keys, 400, |s, p| answers(s, p, &f2, text));
    }
    let mut f = Demo::new();
    f.search("ㅂㅅ");
    s.draw("found", &f, shelf(Shelf::Found), 320, |s, p| list(s, p, &f, 1, 0, 2, UP, 0.0));

    // Settings
    for (name, k, part) in
        [("settings", PLAIN, 0), ("settings-en", english(PLAIN), 1), ("settings-large", large(PLAIN), 0)]
    {
        let k = Look { page: Page::Settings, ..k };
        s.draw(name, &d, k, 320, |s, p| {
            let w = p.words;
            s.ground(p, Page::Settings);
            tabs(s, p, 4, None);
            let at: [Rect; 4] = core::array::from_fn(|i| Rect::new(10.0 + 75.0 * i as f32, 31.0, 75.0, 25.0));
            let mut f = [UP; 4];
            f[part].on = true;
            f[3] = DOWN;
            s.parts(p, &at, &[w.parts[0], w.parts[1], w.parts[2], w.parts[3]], &f);
            let high = if p.large { 29.0 } else { 24.0 };
            let lines: [(&str, &[&str], usize); 6] = if part == 0 {
                let depths = &["0", "1", "2", "3", "4"];
                [
                    (w.theme, &["음반 가게"], 0),
                    (w.language, &[w.system, "한국어", "English"], 1),
                    (w.letters, &w.sizes, p.large as usize),
                    (w.depth, depths, 2),
                    (w.dim, &w.dims, 1),
                    (w.opening, &w.openings, 2),
                ]
            } else {
                [
                    (w.clicks, &w.click, 1),
                    (w.eq, &w.eqs[..1], 0),
                    (w.level, &w.levels, 2),
                    (w.output, &w.outputs, 0),
                    (w.hand, &w.hands, 0),
                    (w.lid_keys, &[w.off, w.on], 1),
                ]
            };
            for (i, (name, v, now)) in lines.into_iter().take(if p.large { 4 } else { 6 }).enumerate() {
                let mut f = [UP; 6];
                if i == 2 {
                    f = [CHOSEN; 6];
                }
                if i == 3 {
                    f[0] = DOWN;
                }
                s.setting(p, Rect::new(10.0, 57.0 + high * i as f32, 300.0, high), name, v, now, &f[..v.len()]);
            }
            s.mini(p, &d.now(), Feel { chosen: true, ..UP });
        });
    }
    let card = Look { page: Page::Settings, ..PLAIN };
    s.draw("facts", &d, card, 320, |s, p| {
        s.ground(p, Page::Settings);
        tabs(s, p, 4, None);
        let w = p.words;
        for (i, (a, b)) in [
            (w.title, "여름 끝의 버스"),
            (w.artist, "오후네시"),
            (w.format, "FLAC 24/96"),
            (w.folder, "/Music/오후네시/2011 퇴근길 모음/디스크 1"),
        ]
        .into_iter()
        .enumerate()
        {
            s.fact(p, Rect::new(10.0, 34.0 + 24.0 * i as f32, 300.0, 24.0), a, b);
        }
        s.note(p, "이어폰 없이 덮어서 멈춤", 1.0);
        s.mini(p, &d.now(), DOWN);
    });

    // Words of the song, the drawer, a sheet, a strip of letters under the finger
    let page = |page| Look { page, ..PLAIN };
    s.draw("lyrics", &d, page(Page::Lyrics), 320, |s, p| {
        s.ground(p, Page::Lyrics);
        tabs(s, p, 0, None);
        s.head(p, "여름 끝의 버스", "오후네시", None);
        for (i, l) in d.lines.iter().take(6).enumerate() {
            let f = if i == 2 {
                ON
            } else if i == 4 {
                DOWN
            } else {
                UP
            };
            s.line(p, Rect::new(9.0, 55.0 + 24.0 * i as f32, 302.0, 24.0), &l.text, f);
        }
        s.mini(p, &d.now(), UP);
    });
    s.draw("drawer", &d, page(Page::Drawer), 320, |s, p| {
        s.ground(p, Page::Drawer);
        tabs(s, p, 3, None);
        s.mini(p, &d.now(), UP);
    });
    for (name, t) in [("sheet", 1.0), ("sheet-half", 0.25)] {
        s.draw(name, &d, shelf(Shelf::Songs), 320, |s, p| {
            list(s, p, &d, 1, 10, 12, UP, 0.0);
            let r = Rect::new(66.0, 28.0, 128.0, 7.0 * 24.0);
            s.sheet(p, r, at::TABS[1], t);
            if t == 1.0 {
                for (i, k) in p.words.kinds.iter().enumerate() {
                    let f = if i == 1 {
                        Feel { chosen: true, t: 1.0, ..ON }
                    } else if i == 4 {
                        DOWN
                    } else {
                        UP
                    };
                    s.choice(p, Rect::new(r.x, r.y + 24.0 * i as f32, r.w, 24.0), k, f);
                }
            } else {
                s.bubble(p, 90.0, "ㅂ", 1.0);
            }
        });
    }
    // The sliders and the meter
    for (name, on) in [("equalizer", true), ("equalizer-off", false)] {
        s.draw(name, &d, page(Page::Settings), 320, |s, p| {
            s.ground(p, Page::Settings);
            tabs(s, p, 4, None);
            s.setting(
                p,
                Rect::new(10.0, 32.0, 300.0, 24.0),
                p.words.eq,
                &[p.words.off, p.words.on],
                on as usize,
                &[UP; 2],
            );
            let gains = if on { [8, 6, 2, -3, -6, -2, 3, 9, 14, 24] } else { [0; 10] };
            let mut feel = [UP; 10];
            if on {
                feel[4] = Feel { chosen: true, ..DOWN };
            }
            s.equalizer(
                p,
                &at::EQ,
                &gains,
                &["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"],
                &feel,
                on,
            );
            s.mini(p, &d.now(), UP);
        });
    }
    let wave = |f: f32, g: f32| -> Vec<u8> {
        (0..96).map(|i| (128.0 + 70.0 * (i as f32 * f).sin() + 45.0 * (i as f32 * g + 1.0).sin()) as u8).collect()
    };
    let bands: [u8; 24] = core::array::from_fn(|i| (215.0 - 5.0 * i as f32 + 40.0 * (i as f32 * 1.9).sin()) as u8);
    let peaks = bands.map(|b| b.saturating_add(26));
    s.draw("top-spectrum", &d, PLAIN, 400, |s, p| {
        s.spectrum(p, at::SPECTRUM, &wave(0.35, 0.93), &wave(0.31, 1.1), &bands, &peaks, [236, 180]);
        s.status(p, &d.status());
    });
    s.draw("top-spectrum-still", &d, PLAIN, 400, |s, p| {
        s.spectrum(p, at::SPECTRUM, &[128; 96], &[128; 96], &[0; 24], &[0; 24], [0; 2]);
        s.status(p, &d.status());
    });
    // Words over the scene
    if let Some(mut shop) = Some(Shop::new()) {
        let m = Moment { model: &d, dt: 0.05, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        s.draw("top-lyrics", &d, PLAIN, 400, |s, p| {
            shop.scene().step(&m);
            shop.scene().draw(&m, p.list, p.letters);
            s.status(p, &Status { sleep: Some(30), charging: true, scan: Some((1204, 1204)), battery: 1, ..d.status });
            s.lyrics(p, ["창문에 기댄 얼굴 위로", "여름의 끝을 지나는 버스", "우리는 아무 말도 없이"], 1.0);
        });
    }
}
fn answers(s: &mut Shop, p: &mut Pen, d: &Demo, text: &str) {
    let n = d.rows(Shelf::Found);
    let rows: Vec<_> = (0..n.min(6))
        .map(|i| {
            let r = d.row(Shelf::Found, i).unwrap();
            let hit = r.name.find(text).filter(|_| !text.is_empty()).map(|a| a..a + text.len());
            (r, hit)
        })
        .collect();
    s.answers(p, &rows, 0, n, (n > 1).then_some(1));
    s.status(p, &d.status());
}
