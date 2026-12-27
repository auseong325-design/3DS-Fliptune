// SPDX-License-Identifier: MIT
//! All that a file of pictures and shapes holds, as the console will draw it: `shots/group-<name>.png`.
//!     cargo run --release -p ft-soft --example group -- assets/cassette.ftg [mesh:texture ...]
//! Pictures lie on a grey check in their own size, numbered from the top; shapes are shown from five sides, with the texture
//! that `mesh:texture` names. Prints the size of every entry.
use ft_draw::{Camera, Group, List, Look, Mat, Rgba, Tex};
use ft_soft::{Chip, Image, Level, Pic};
use std::f32::consts::{FRAC_PI_2, PI};
use std::path::Path;

fn picture(l: &Level) -> Image {
    let on = |i: usize| {
        let ground = if (i % l.w / 8 + i / l.w / 8) % 2 == 0 { 96 } else { 72 };
        let [r, g, b, a] = l.points[i].map(|v| v as u32);
        [r, g, b].map(|v| ((v * a + ground * (255 - a)) / 255) as u8)
    };
    Image { w: l.w, h: l.h, rgb: (0..l.w * l.h).flat_map(on).collect() }
}
/// Turns round x and y: in front, from three quarters, from the side, from behind, from above
const SIDES: [(f32, f32); 5] = [(0.0, 0.0), (0.45, -0.6), (0.0, -FRAC_PI_2), (0.0, PI), (FRAC_PI_2, 0.0)];
fn shape(chip: &Chip, g: &Group, i: usize, tex: Tex) -> Image {
    let corners = g.solid(i).unwrap().corners.as_chunks::<36>().0;
    let place = |c: &[u8; 36], k: usize| f32::from_le_bytes(c.as_chunks::<4>().0[k]);
    let ends = |k: usize| {
        let all = || corners.iter().map(|c| place(c, k));
        (all().fold(f32::MAX, f32::min), all().fold(f32::MIN, f32::max))
    };
    let e = [ends(0), ends(1), ends(2)];
    let mid = e.map(|(a, b)| (a + b) / 2.0);
    let r = e.iter().map(|(a, b)| (b - a).powi(2)).sum::<f32>().sqrt() / 2.0;
    let views = SIDES.map(|(x, y)| {
        let mut l = List::default();
        l.clear(Rgba::hex(0x545C64));
        let (d, fov) = (r * 5.3, 0.4);
        l.camera(Camera { view: Mat::moved(0., 0., -d), fov, near: d - r * 1.1, far: d + r * 1.1, glass: d, eyes: 0. });
        l.look(&Look::PAINTED);
        let at = Mat::turn_x(x) * Mat::turn_y(y) * Mat::moved(-mid[0], -mid[1], -mid[2]);
        for part in [0, 1] {
            l.mesh(Tex::asset(0, i as u16), part, tex, &at, Rgba::WHITE);
        }
        chip.draw(&l, 200, 200, 0.0)
    });
    Image::beside(&views, 2)
}
fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("which file?");
    let with: Vec<(usize, u16)> = args
        .map(|a| {
            let (m, t) = a.split_once(':').expect("mesh:texture");
            (m.parse().unwrap(), t.parse().unwrap())
        })
        .collect();
    let g = Group::parse(std::fs::read(&path).unwrap()).unwrap();
    let mut chip = Chip::new();
    chip.load(0, &g);
    let mut all = Vec::new();
    for (i, t) in g.entries.iter().enumerate() {
        if let Some(s) = g.solid(i) {
            let n = s.numbers.map(|n| n.len() / 6);
            println!("{i:3} mesh: {} corners, {} + {} triangles, {} bytes", t.w, n[0], n[1], t.len);
            let tex = with.iter().find(|w| w.0 == i).map_or(Tex::NONE, |w| Tex::asset(0, w.1));
            all.push(shape(&chip, &g, i, tex));
        } else {
            println!("{i:3} format {}, {} x {}, flags {}, {} bytes", t.kind, t.w, t.h, t.flags, t.len);
            all.push(picture(&Pic::read(t, g.bytes(t)).levels[0]));
        }
    }
    let shots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shots");
    std::fs::create_dir_all(&shots).unwrap();
    let to = shots.join(format!("group-{}.png", Path::new(&path).file_stem().unwrap().to_string_lossy()));
    Image::below(&all, 6).save_png(&to).unwrap();
    println!("{} bytes, {}", g.data.bytes().len(), to.display());
}
