// SPDX-License-Identifier: MIT
//! The first second as pictures in `shots/opening/`: 14 moments of 0.9 s with both screens and both eyes, how it ends, how it
//! goes over into the first screen of four themes, and what a touch does.
//!     cargo run --release -p ft-view --example opening
use ft_draw::{Cmd, Font, Group, List, Type};
use ft_soft::{Chip, Image};
use ft_view::{art, demo::Demo, scene::opening::Opening, skin, Input, Keys, Setting, View};
use std::path::Path;

/// The whole player from its first picture on, `theme` behind the opening; a finger on the glass from `touched` ms on.
/// One picture for each of `at` (milliseconds since the first line).
fn player(root: &Path, theme: i32, touched: u64, at: &[u64]) -> Image {
    let file = |n: String| std::fs::read(root.join(n)).unwrap();
    let fonts = ["small", "body", "bold", "title", "pen"].map(|n| file(format!("assets/fonts/{n}.ftf")));
    let mut chip = Chip::new();
    for g in [art::CRATES, art::DEMO, art::FACE, skin::theme(theme).group()] {
        chip.load(g, &Group::parse(file(format!("assets/{}.ftg", art::GROUPS[g as usize]))).unwrap());
    }
    let (mut view, mut demo) = (View::new(fonts.into()).unwrap(), Demo::new());
    demo.settings[Setting::Theme as usize] = theme;
    demo.settings[Setting::Opening as usize] = 2;
    let mut all = Vec::new();
    for n in 0..at[at.len() - 1] * 60 / 1000 + 4 {
        // two steps only begin
        let ms = (n * 1000 / 60).saturating_sub(33);
        let touch = (ms >= touched).then_some((160.0, 134.0));
        view.frame(
            &demo,
            &Input {
                now: n * 1000 / 60,
                dt: 16 + (n % 3 > 0) as u32,
                touch,
                keys: Keys(0),
                depth: 1.0,
                ..Input::default()
            },
            &mut vec![],
        );
        demo.pass(16);
        view.uploads().iter().for_each(|u| chip.upload(u));
        if at.get(all.len()).is_some_and(|&t| ms >= t) {
            all.push(Image::below(&[chip.draw(&view.top, 400, 240, 0.0), chip.draw(&view.bottom, 320, 240, 0.0)], 0));
        }
    }
    Image::beside(&all, 8)
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let shots = root.join("shots/opening");
    std::fs::create_dir_all(&shots).unwrap();
    let mut chip = Chip::new();
    chip.load(art::FACE, &Group::parse(std::fs::read(root.join("assets/face.ftg")).unwrap()).unwrap());
    let mut letters = Type::new();
    letters.add(Font::Small, std::fs::read(root.join("assets/fonts/small.ftf")).unwrap()).unwrap();
    let (mut top, mut bottom) = (List::default(), List::default());
    let (mut opening, mut time) = (Opening::new("", true), 0.0);
    (0..2).for_each(|_| _ = opening.step(0.0, false));
    // the middle, the left and the right eye
    let mut both = |to: f32| {
        while to - time > 0.08 {
            opening.step(0.08, false);
            time += 0.08;
        }
        opening.step(to - time, false);
        time = to;
        letters.begin();
        opening.draw(1.0, &mut top, &mut bottom, &mut letters);
        letters.uploads().iter().for_each(|u| chip.upload(u));
        println!("{time:.2} s: above {:?}, below {:?}", chip.count(&top), chip.count(&bottom));
        [0.0, -0.5, 0.5]
            .map(|eye| Image::below(&[chip.draw(&top, 400, 240, eye), chip.draw(&bottom, 320, 240, 0.0)], 0))
    };
    let first: Vec<[Image; 3]> = (1..=14).map(|i| both(0.9 / 14.0 * i as f32)).collect();
    let eye = |n: usize| -> Vec<Image> { first.iter().map(|m| m[n].clone()).collect() };
    let save = |name: &str, im: Image| im.save_png(&shots.join(name)).unwrap();
    save("strip.png", Image::below(&[Image::beside(&eye(1), 8), Image::beside(&eye(2), 8)], 24));
    let rows: Vec<Image> = eye(0).chunks(5).map(|e| Image::beside(e, 8)).collect();
    save("sheet.png", Image::below(&rows, 8));
    save("complete.png", first[13][0].clone());
    let ends: Vec<Image> = [1.2, 2.6, 2.7, 2.8, 2.95, 3.1, 3.23].iter().map(|&t| both(t)[0].clone()).collect();
    save("end.png", Image::beside(&ends, 8));
    let at = [1100, 2600, 2800, 3000, 3200, 3250, 3300, 3400, 3500, 3650];
    save("over.png", Image::below(&[0, 1, 2, 18].map(|theme| player(&root, theme, u64::MAX, &at)), 8));
    let at = [280, 300, 317, 333, 350, 367, 383, 400, 420, 600];
    save("touched.png", Image::below(&[0, 1, 2, 18].map(|theme| player(&root, theme, 300, &at)), 8));
    // the box alone and four times as large, for `art/face/icon.py`
    let mut opening = Opening::new("", false);
    (0..11).for_each(|_| _ = opening.step(0.1, false));
    letters.begin();
    opening.draw(1.0, &mut top, &mut bottom, &mut letters);
    top.cmds.retain(|c| !matches!(c, Cmd::Tris { .. }));
    save("box.png", chip.draw(&top, 1600, 960, 0.0));
}
