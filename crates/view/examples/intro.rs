// SPDX-License-Identifier: MIT
//! Silent GitHub opening. Run bash tools/opening-gif.sh from the project root.
use ft_draw::{Group, List, Type};
use ft_soft::{Chip, Image};
use ft_view::{art, scene::opening::Opening};
use std::io::{self, Write};
use std::path::Path;

const WIDTH: usize = 512;
const HEIGHT: usize = 336;

fn frame(chip: &Chip, opening: &mut Opening, letters: &mut Type) -> Image {
    let (mut box_art, mut title) = (List::default(), List::default());
    letters.begin();
    opening.draw(0., &mut box_art, &mut title, letters);

    // Supersample the paths and the live model together. The solid camera uses
    // viewport dimensions for projection while the 2D ink uses vertex positions.
    for v in &mut box_art.verts {
        v.x *= 2;
        v.y *= 2;
    }
    let box_art = chip.draw(&box_art, 800, 480, 0.);
    let name = chip.draw(&title, 320, 240, 0.);
    let mut out = Image { w: WIDTH, h: HEIGHT, rgb: vec![0; 3 * WIDTH * HEIGHT] };
    for y in 0..240 {
        for x in 0..400 {
            let (a, b) = (x * 2, y * 2);
            let samples = [box_art.at(a, b), box_art.at(a + 1, b), box_art.at(a, b + 1), box_art.at(a + 1, b + 1)];
            let offset = 3 * ((y + 5) * WIDTH + x + (WIDTH - 400) / 2);
            for c in 0..3 {
                let sum: u16 = samples.iter().map(|s| u16::from(s[c])).sum();
                out.rgb[offset + c] = ((sum + 2) / 4) as u8;
            }
        }
    }
    // Keep the hand-lettered grid, dropping the empty space around the name.
    for y in 0..240 {
        for x in 0..320 {
            let colour = name.at(x, y);
            if colour == [0; 3] {
                continue;
            }
            assert!((80..240).contains(&x) && (98..142).contains(&y));
            let left = (WIDTH - 320) / 2 + 2 * (x - 80);
            let top = 244 + 2 * (y - 98);
            for row in top..top + 2 {
                let i = 3 * (row * WIDTH + left);
                out.rgb[i..i + 3].copy_from_slice(&colour);
                out.rgb[i + 3..i + 6].copy_from_slice(&colour);
            }
        }
    }
    out
}

fn main() -> io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut chip = Chip::new();
    chip.load(art::FACE, &Group::parse(std::fs::read(root.join("assets/face.ftg"))?).unwrap());
    let mut letters = Type::new();
    let mut opening = Opening::new("", false);
    let mut out = io::BufWriter::new(io::stdout().lock());
    for _ in 0..2 {
        opening.step(0., false);
    }
    for tick in 1..=156 {
        assert!(opening.step(1. / 60., false));
        if tick % 2 == 0 {
            out.write_all(&frame(&chip, &mut opening, &mut letters).rgb)?;
        }
    }
    out.flush()
}
