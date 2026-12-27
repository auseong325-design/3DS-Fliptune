// SPDX-License-Identifier: MIT
//! The letters of the languages of the screens beside Korean and English: a menu, a row of a list, a head, a title and a note
//! in the hand, as shots/tongues-1.png …, twice as large. What is said is in `crates/draw/tests/tongues.txt`.
//!     cargo run -p ft-soft --example tongues
//! or whole sentences of single languages from `lang/`, three times as large, as shots/say-<code>.png
//!     cargo run -p ft-soft --example tongues -- th,ar [a word in the sentences]
use ft_draw::{Align, Font, List, Rect, Rgba, Type};
use ft_soft::{Chip, Image};
use std::path::Path;

const FONTS: [(Font, &str); 5] =
    [(Font::Small, "small"), (Font::Body, "body"), (Font::Bold, "bold"), (Font::Title, "title"), (Font::Pen, "pen")];

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |name: &str| std::fs::read(root.join(format!("assets/fonts/{name}.ftf"))).ok();
    let mut t = Type::new();
    for (f, name) in FONTS {
        t.add(f, read(name).unwrap()).unwrap();
        if let Some(data) = read(&format!("more-{name}")) {
            t.add_more(f, &data[..Type::head(*data.first_chunk().unwrap()).unwrap()]).unwrap();
        }
    }
    std::fs::create_dir_all(root.join("shots")).unwrap();
    if let Some(codes) = std::env::args().nth(1) {
        let word = std::env::args().nth(2).unwrap_or_default();
        let mut chip = Chip::new();
        codes.split(',').for_each(|code| sentences(&mut t, &root, &mut chip, code, &word));
        return;
    }
    let text = std::fs::read_to_string(root.join("crates/draw/tests/tongues.txt")).unwrap();
    let tongues: Vec<Vec<&str>> = text.lines().map(|l| l.split('\t').collect()).collect();
    let (mut chip, mut pages) = (Chip::new(), Vec::new());
    for some in tongues.chunks(6) {
        pages.push(sheet(&mut t, &root, &mut chip, &mut |t, l| {
            for (i, words) in some.iter().enumerate() {
                let (x, y) = (4.0 + 133.0 * (i % 3) as f32, 4.0 + 118.0 * (i / 3) as f32);
                let mut put = |f: Font, down: f32, s: &str, ink: u32| {
                    let at = Rect::new(x, y + down, 126.0, 0.0);
                    t.draw_in(l, f, at, Align::Left, Rgba::hex(ink), s);
                };
                put(Font::Small, 0.0, &format!("{} Aa 가", words[0]), 0xCE543E);
                put(Font::Title, 11.0, &format!("{} Aa 가", words[1]), 0x342A28);
                put(Font::Bold, 33.0, words[2], 0x342A28);
                put(Font::Body, 50.0, words[3], 0x342A28);
                put(Font::Small, 67.0, words[4], 0x342A28);
                put(Font::Pen, 82.0, words[5], 0x2B4A78);
            }
        }));
    }
    for (n, four) in pages.chunks(4).enumerate() {
        let rows: Vec<_> = four.chunks(2).map(|p| Image::beside(p, 2)).collect();
        Image::below(&rows, 2).zoom(2).save_png(&root.join(format!("shots/tongues-{}.png", n + 1))).unwrap();
    }
}
/// One picture, drawn again until all its letters have come from the second files
fn sheet(t: &mut Type, root: &Path, chip: &mut Chip, draw: &mut dyn FnMut(&mut Type, &mut List)) -> Image {
    loop {
        let mut l = List::default();
        t.begin();
        l.clear(Rgba::hex(0xFAF4E2));
        draw(t, &mut l);
        t.uploads().iter().for_each(|u| chip.upload(u));
        let needs = t.wants();
        for n in &needs {
            let data = std::fs::read(root.join(format!("assets/fonts/more-{}.ftf", FONTS[n.font as usize].1))).unwrap();
            t.give(*n, data[n.at as usize..][..n.len as usize].to_vec());
        }
        if needs.is_empty() {
            return chip.draw(&l, 400, 240, 0.0);
        }
    }
}
/// Four sentences, each in all five fonts
fn sentences(t: &mut Type, root: &Path, chip: &mut Chip, code: &str, word: &str) {
    let all = std::fs::read_to_string(root.join(format!("lang/{code}.tsv"))).unwrap();
    let room = |s: &&str| s.contains(word) && !s.contains('|') && t.width(Font::Title, s) < 392;
    let mut some: Vec<&str> = all.lines().filter_map(|l| l.split('\t').nth(2)).filter(room).collect();
    some.sort_by_key(|s| core::cmp::Reverse(t.width(Font::Title, s)));
    let pages: Vec<Image> = some
        .chunks(2)
        .take(2)
        .map(|two| {
            sheet(t, root, chip, &mut |t, l| {
                let mut y = 6.0;
                for s in two {
                    for (f, _) in FONTS {
                        let at = Rect::new(4.0, y, 392.0, 0.0);
                        let side = if ft_text::turn::from_right(s) { Align::Right } else { Align::Left };
                        t.draw_in(l, f, at, side, Rgba::hex(0x342A28), s);
                        y += t.line(f).0 as f32 + 4.0;
                    }
                    y += 6.0;
                }
            })
        })
        .collect();
    some.iter().take(4).for_each(|s| println!("{code}\t{s}"));
    Image::below(&pages, 0).zoom(3).save_png(&root.join(format!("shots/say-{code}.png"))).unwrap();
}
