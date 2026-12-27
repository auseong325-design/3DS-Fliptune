// SPDX-License-Identifier: MIT
//! The keyboards of the search in every language, drawn by any theme.
//!   cargo run --release -p ft-view --example keys -- [theme number,...] [language,...] [shift] [second]   → shots/keys-<theme>.png,
//! or the strips of letters with `strip`, or one sheet of all these themes when there are more themes than languages
use ft_draw::{Font, Group, List, Rgba, Type};
use ft_soft::{Chip, Image};
use ft_text::tongue;
use ft_view::{
    art,
    demo::Demo,
    keys::{Key, Keyboard},
    kit,
    model::Head,
    scene::Moment,
    skin,
    skin::{Feel, Page, Pen},
    words::words,
    Shelf,
};
use std::path::Path;

fn main() {
    ft_view::themes::show_drafts();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let list = |i: usize, all: &str| args.get(i).map_or(all, |s| s).split(',').map(String::from).collect::<Vec<_>>();
    let has = |word: &str| args.iter().any(|a| a == word);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |n: &str| std::fs::read(root.join("assets").join(n)).unwrap();
    let languages = list(1, "en,de,fr,tr,hu,vi,ru,uk,bg,sr,kk,mn,el,ka,hy,th,he,ar,fa,ja,zh-Hant,ko");
    let themes = list(0, "0");
    let strip = has("strip");
    let mut sheet = vec![];
    for theme in themes.iter().map(|n| n.parse::<i32>().unwrap()) {
        let mut look = skin::theme(theme);
        let mut letters = Type::new();
        for (f, n) in [(Font::Small, "small"), (Font::Body, "body"), (Font::Bold, "bold"), (Font::Title, "title")] {
            letters.add(f, read(&format!("fonts/{n}.ftf"))).unwrap();
            if f != Font::Bold {
                let more = read(&format!("fonts/more-{n}.ftf"));
                letters.add_more(f, &more[..Type::head(more[..8].try_into().unwrap()).unwrap()]).unwrap();
            }
        }
        let mut chip = Chip::new();
        for g in [art::UI, art::CRATES, art::DEMO, look.group()] {
            if let Ok(d) = std::fs::read(root.join(format!("assets/{}.ftg", art::GROUPS[g as usize]))) {
                chip.load(g, &Group::parse(d).unwrap());
            }
        }
        let demo = Demo::new();
        let m = Moment { model: &demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let shots: Vec<Image> = languages
            .iter()
            .map(|code| loop {
                let mut b = Keyboard::new(tongue::by_code(code).unwrap());
                b.second = has("second");
                if has("shift") {
                    b.press(Key::Shift, false, 1000);
                }
                b.press(Key::Letter(5), false, 0);
                let mut l = List::default();
                l.clear(Rgba::BLACK);
                letters.begin();
                let words = words(2);
                let mut p = Pen {
                    list: &mut l,
                    letters: &mut letters,
                    words,
                    m: &m,
                    large: false,
                    page: Page::Search,
                    shelf: Shelf::Found,
                    index: 0,
                    run: 0.0,
                    clip: None,
                    end: None,
                    naming: false,
                    keys: b.face(),
                    twin: ("", 0),
                    wait: kit::STILL,
                };
                look.ground(&mut p, Page::Search);
                look.typed(&mut p, &b.text, b.open(), true);
                let names = ft_text::order::names(ft_text::Order::of(b.tongue));
                let heads: Vec<_> = names.iter().zip(0..).map(|(&letter, row)| Head { letter, row }).collect();
                let at = look.places().letters;
                let marks: Vec<_> = kit::marks(at.h, &heads).collect();
                if strip {
                    look.letters(&mut p, &marks, Some(2), Feel::default());
                    look.bubble(&mut p, at.y + 40.0, names[names.len() / 3], 1.0);
                }
                for (k, at) in b.face().places().filter(|_| !strip) {
                    let feel = Feel { down: b.face().open(k), ..Feel::default() };
                    look.key(&mut p, at, b.name(k, words), Keyboard::kind(k), feel);
                    if let Some(d) = b.face().held(k) {
                        look.digit(&mut p, at, d);
                    }
                }
                for u in letters.uploads() {
                    chip.upload(&u);
                }
                // letters of the second files come one block after the other
                match letters.wants().first() {
                    Some(&n) => {
                        let name = ["small", "body", "bold", "title", "pen"][n.font as usize];
                        let more = read(&format!("fonts/more-{name}.ftf"));
                        letters.give(n, more[n.at as usize..][..n.len as usize].to_vec());
                    }
                    None => break chip.draw(&l, 320, 240, 0.0),
                }
            })
            .collect();
        if themes.len() > languages.len() {
            sheet.extend(shots);
            continue;
        }
        let rows: Vec<Image> = shots.chunks(4).map(|r| Image::beside(r, 6)).collect();
        let path = root.join(format!("shots/keys-{theme}.png"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        Image::below(&rows, 6).save_png(&path).unwrap();
    }
    if !sheet.is_empty() {
        let rows: Vec<Image> = sheet.chunks(5).map(|r| Image::beside(r, 6)).collect();
        Image::below(&rows, 6).save_png(&root.join("shots/keys.png")).unwrap();
    }
}
