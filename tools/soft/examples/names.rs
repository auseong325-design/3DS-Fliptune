// SPDX-License-Identifier: MIT
//! Names in many languages (`crates/draw/tests/names.txt`) in the small, the body and the title font, as shots/names-1.png …,
//! three times as large, and shots/names.png, all of them as they are.
//!     cargo run -p ft-soft --example names
use ft_draw::{Align, Font, List, Rect, Rgba, Type};
use ft_soft::{Chip, Image};
use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |name: &str| std::fs::read(root.join(format!("assets/fonts/{name}.ftf"))).unwrap();
    let second = |f: Font| ["more-small", "more-body", "", "more-title", "more-pen"][f as usize];
    let mut t = Type::new();
    for (f, name) in [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen]
        .into_iter()
        .zip(["small", "body", "bold", "title", "pen"])
    {
        t.add(f, read(name)).unwrap();
        if !second(f).is_empty() {
            let data = read(second(f));
            t.add_more(f, &data[..Type::head(*data.first_chunk().unwrap()).unwrap()]).unwrap();
        }
    }
    let names = std::fs::read_to_string(root.join("crates/draw/tests/names.txt")).unwrap();
    let names: Vec<_> = names.lines().map(|l| l.split_once('\t').unwrap()).collect();
    let (mut chip, mut l, mut pages) = (Chip::new(), List::default(), Vec::new());
    for some in names.chunks(10) {
        loop {
            t.begin();
            l.clear(Rgba::hex(0xFAF4E2));
            for (row, name) in core::iter::once("여름 Summer 夏").chain(some.iter().map(|n| n.1)).enumerate() {
                let y = 2.0 + 21.5 * row as f32;
                let ink = Rgba::hex(if row == 0 { 0xCE543E } else { 0x342A28 });
                for (f, x, w) in [(Font::Small, 4.0, 108.0), (Font::Body, 116.0, 126.0), (Font::Title, 246.0, 152.0)] {
                    // all of them on one line, as they stand beside each other in a list
                    let y = y + 15.0 - t.line(f).1 as f32;
                    t.draw_in(&mut l, f, Rect::new(x, y, w, 0.0), Align::Left, ink, name);
                }
            }
            t.uploads().iter().for_each(|u| chip.upload(u));
            let needs = t.wants();
            for n in &needs {
                t.give(*n, read(second(n.font))[n.at as usize..][..n.len as usize].to_vec());
            }
            if needs.is_empty() {
                break;
            }
        }
        pages.push(chip.draw(&l, 400, 240, 0.0));
    }
    std::fs::create_dir_all(root.join("shots")).unwrap();
    let rows: Vec<_> = pages.chunks(3).map(|p| Image::beside(p, 4)).collect();
    Image::below(&rows, 4).save_png(&root.join("shots/names.png")).unwrap();
    for (i, p) in pages.chunks(2).enumerate() {
        Image::below(p, 2).zoom(3).save_png(&root.join(format!("shots/names-{}.png", i + 1))).unwrap();
    }
}
