// SPDX-License-Identifier: GPL-3.0-only
//! Photographs finished toys as they lie in the drawer, turned as their pictures there, into shots/photo/<name>.png: on black,
//! and beside it on white, the origin of the thing in the middle. One with other print on it for whom does not read Korean has a
//! second one, <name>.en.png, and one that can look otherwise when it is put back <name>.1.png and so on. `art/things/make.py
//! solid` makes the pictures of the drawer out of them.
//!     cargo run --release -p ft-table --example photo
use ft_draw::{Font, Group, List, Rgba, Type};
use ft_soft::{Chip, Image};
use ft_table::lying::{Lies, THINGS};
use ft_view::{
    art,
    demo::Demo,
    model::Playing,
    scene::Moment,
    toy::{
        self,
        room::{Held, Hold},
        Toy,
    },
    Input, Keys,
};
use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut letters = Type::new();
    let small = std::fs::read(root.join("assets/fonts/small.ftf")).unwrap();
    [Font::Small, Font::Pen].into_iter().for_each(|f| letters.add(f, small.clone()).unwrap());
    // what is written on them is written by the drawer
    let mut demo = Demo::new();
    demo.state = Playing::Nothing;
    std::fs::create_dir_all(root.join("shots/photo")).unwrap();
    for t in THINGS {
        let Some(toy) = toy::toy(t.number).filter(|t| t.hold(true).is_some()) else { continue };
        let mut chip = Chip::new();
        for &g in [toy.group(), art::DEMO].iter().chain(toy.also()) {
            let name = root.join(format!("assets/{}.ftg", art::GROUPS[g as usize]));
            chip.load(g, &Group::parse(std::fs::read(name).unwrap()).unwrap());
        }
        let name = art::GROUPS[toy.group() as usize];
        let [ko, en] = [true, false].map(|korean| {
            demo.status.language = if korean { 1 } else { 2 };
            let mut toy = toy::toy(t.number).unwrap();
            for n in 0..90 {
                let m = Moment { model: &demo, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
                toy.step(&m, &Input { now: 1000 + n * 17, dt: 17, ..Input::default() }, &mut Vec::new());
            }
            let on = [0u32, 0xFFFFFF].map(|c| one(&mut *toy, t.lies, Rgba::hex(c), &demo, &mut chip, &mut letters));
            Image::beside(&on, 0)
        });
        ko.save_png(&root.join(format!("shots/photo/{name}.png"))).unwrap();
        let other = ko.rgb.iter().zip(&en.rgb).filter(|(a, b)| a.abs_diff(**b) > 40).count() > 60;
        let second = root.join(format!("shots/photo/{name}.en.png"));
        if other {
            en.save_png(&second).unwrap();
        } else if second.exists() {
            std::fs::remove_file(second).unwrap();
        }
        for k in 1..toy::looks(t.number) {
            demo.status.language = 1;
            let mut toy = toy::toy(t.number).unwrap();
            for n in 0..90 + 60 * k as u64 {
                // Y gives it the next one
                let keys = if n % 60 == 50 && n / 60 < k as u64 { Keys::Y } else { Keys(0) };
                let m = Moment { model: &demo, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
                toy.step(&m, &Input { now: 1000 + n * 17, dt: 17, keys, ..Input::default() }, &mut Vec::new());
            }
            let on = [0u32, 0xFFFFFF].map(|c| one(&mut *toy, t.lies, Rgba::hex(c), &demo, &mut chip, &mut letters));
            Image::beside(&on, 0).save_png(&root.join(format!("shots/photo/{name}.{k}.png"))).unwrap();
        }
        println!("{name}{}", if other { ", and in English" } else { "" });
    }
}
/// Sixteen times, each a quarter of a point aside, for soft edges
fn one(toy: &mut dyn Toy, lies: &Lies, ground: Rgba, demo: &Demo, chip: &mut Chip, t: &mut Type) -> Image {
    let mut sum = vec![0u32; 320 * 240 * 3];
    let hold = toy.hold(true).unwrap_or(Hold::straight(lies.cm, (160.0, 120.0), 0.0));
    for k in 0..16 {
        let at = (159.625 + (k % 4) as f32 * 0.25, 119.625 + (k / 4) as f32 * 0.25);
        // as the drawer holds it up, before the thing itself has moved
        let eye = Held { at, cm: lies.cm, turn: lies.turn, size: (0.0, 0.0) }.to(&hold, 0.0, true);
        let mut l = List::default();
        l.clear(ground);
        t.begin();
        let m = Moment { model: demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        toy.alone(&m, eye, true, &mut l, t);
        // what stands on the keys never changes with the song: here the player only does the work of the printer
        if toy.group() == art::KEYS {
            t.uploads().iter().for_each(|u| chip.upload(u));
        }
        sum.iter_mut().zip(&chip.draw(&l, 320, 240, 0.0).rgb).for_each(|(s, v)| *s += *v as u32);
    }
    Image { w: 320, h: 240, rgb: sum.iter().map(|s| (s / 16) as u8).collect() }
}
