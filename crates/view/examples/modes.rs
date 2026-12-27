// SPDX-License-Identifier: MIT
//! python3 tools/words.py pack shots/modes/words
//! cargo run --release -p ft-view --example modes
//! One sheet per theme, rows ko/en/de/ar, each ordinary then large.
//! Columns: neither, shuffle, repeat all, repeat one, A-B. Same song and instant throughout.
use ft_draw::Group;
use ft_soft::{Chip, Image};
use ft_text::tongue;
use ft_view::{
    art,
    demo::Demo,
    skin,
    words::{keep, Words},
    Input, Setting, View,
};
use std::{fs, path::Path};

fn save(dir: &Path, name: &str, rows: &[Image]) {
    let mut sheet = Image::below(rows, 2);
    sheet.save_png(&dir.join(format!("{name}.png"))).unwrap();
    for rgb in sheet.rgb.as_chunks_mut::<3>().0 {
        let y = (77 * rgb[0] as u32 + 150 * rgb[1] as u32 + 29 * rgb[2] as u32 + 128) >> 8;
        rgb.fill(y as u8);
    }
    sheet.save_png(&dir.join(format!("{name}-grey.png"))).unwrap();
}

fn main() {
    let dir = Path::new("shots/modes");
    let languages = ["ko", "en", "de", "ar"].map(|code| {
        let i = tongue::by_code(code).unwrap();
        if i >= 2 {
            let bytes = fs::read(dir.join(format!("words/{code}.ftw"))).unwrap();
            keep(Words::load(&tongue::ALL[i], &bytes).unwrap());
        }
        i as i32 + 1
    });
    let fonts = ["small", "body", "bold", "title", "pen"].map(|f| fs::read(format!("assets/fonts/{f}.ftf")).unwrap());
    let mut demo = Demo::new();
    demo.settings[Setting::Opening as usize] = 0;
    demo.settings[Setting::Motion as usize] = 0;
    demo.cover = false;
    for (theme, _) in skin::offers() {
        let group = skin::theme(theme).group();
        let id = art::GROUPS[group as usize];
        let mut chip = Chip::new();
        for g in [art::CRATES, art::DEMO, art::FACE, group] {
            let file = fs::read(format!("assets/{}.ftg", art::GROUPS[g as usize])).unwrap();
            chip.load(g, &Group::parse(file).unwrap());
        }
        demo.settings[Setting::Theme as usize] = theme;
        let mut lower = Vec::new();
        let mut upper = Vec::new();
        for language in languages {
            demo.settings[Setting::Language as usize] = language;
            for large in [0, 1] {
                demo.settings[Setting::Letters as usize] = large;
                let mut view = View::new(fonts.to_vec()).unwrap();
                let mut signs = Vec::new();
                let row = [0, 1, 2, 3, 4].map(|state| {
                    demo.shuffle = state == 1;
                    demo.repeat = [0, 0, 1, 2, 0][state];
                    demo.ab = if state == 4 { (Some(42000), Some(111000)) } else { (None, None) };
                    view.frame(&demo, &Input::default(), &mut vec![]);
                    for upload in view.uploads() {
                        chip.upload(&upload);
                    }
                    if group == art::TUBE {
                        assert_eq!(chip.missing(&view.top), vec![]);
                        signs.push(chip.draw(&view.top, 400, 240, 0.0));
                    }
                    assert!(chip.missing(&view.bottom).is_empty());
                    chip.draw(&view.bottom, 320, 240, 0.0)
                });
                lower.push(Image::beside(&row, 2));
                if !signs.is_empty() {
                    upper.push(Image::beside(&signs, 2));
                }
            }
        }
        save(dir, id, &lower);
        if !upper.is_empty() {
            save(dir, "tube-upper", &upper);
        }
        println!("{id}");
    }
}
