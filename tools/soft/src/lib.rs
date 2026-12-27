// SPDX-License-Identifier: MIT
//! Draws the lists of a frame on the PC, point by point, the way the picture chip of the console does it: the same texture
//! files, the same steps of colour, the same mixing in 8 bits, two eyes. Slow and exact; made to look at and to compare.
//!
//! What the chip does is written down at the head of `ft_draw::list`. `tools/pages` compares these pictures with those of the
//! renderer in an emulator. Not known from any document and therefore a guess: the last bit of products and mixtures (cut off
//! here, so a picture may be a step or two darker than the emulator's), and which smaller copy of a texture is taken.
mod png;
mod raster;
mod solid;
mod texture;

use ft_draw::{Blend, Cmd, Group, List, Tex, Upload, Vtx};
use raster::{Canvas, Mix};
use std::collections::BTreeMap;
use std::path::Path;
pub use texture::{Level, Pic};

#[derive(Clone, PartialEq)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    /// red, green, blue
    pub rgb: Vec<u8>,
}
impl Image {
    pub fn save_png(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, png::file(self.w, self.h, &[&self.rgb], 0))
    }
    pub fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let i = 3 * (y * self.w + x);
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }
    /// Every point `n` times as wide and high
    pub fn zoom(&self, n: usize) -> Image {
        let (w, h) = (self.w * n, self.h * n);
        let rgb = (0..w * h).flat_map(|i| self.at(i % w / n, i / w / n)).collect();
        Image { w, h, rgb }
    }
    /// Pictures side by side, or below each other in the middle, with `gap` black points between them
    pub fn beside(all: &[Image], gap: usize) -> Image {
        let w = all.iter().map(|i| i.w).sum::<usize>() + gap * all.len().saturating_sub(1);
        let h = all.iter().map(|i| i.h).max().unwrap_or(0);
        let mut out = Image { w, h, rgb: vec![0; 3 * w * h] };
        let mut x = 0;
        for i in all {
            out.put(i, x, 0);
            x += i.w + gap;
        }
        out
    }
    pub fn below(all: &[Image], gap: usize) -> Image {
        let w = all.iter().map(|i| i.w).max().unwrap_or(0);
        let h = all.iter().map(|i| i.h).sum::<usize>() + gap * all.len().saturating_sub(1);
        let mut out = Image { w, h, rgb: vec![0; 3 * w * h] };
        let mut y = 0;
        for i in all {
            out.put(i, (w - i.w) / 2, y);
            y += i.h + gap;
        }
        out
    }
    fn put(&mut self, i: &Image, x: usize, y: usize) {
        for (n, row) in i.rgb.chunks_exact(3 * i.w.max(1)).enumerate() {
            let at = 3 * ((y + n) * self.w + x);
            self.rgb[at..at + row.len()].copy_from_slice(row);
        }
    }
}
/// The same place seen by one eye and then the other, again and again: what lies deep jumps, the glass stands still.
/// `path` ends in `.png`; it moves in every browser.
pub fn save_moving(path: &Path, frames: &[Image], ms: u16) -> std::io::Result<()> {
    let Some(a) = frames.first() else { return Ok(()) };
    let all: Vec<&[u8]> = frames.iter().filter(|b| (b.w, b.h) == (a.w, a.h)).map(|b| &b.rgb[..]).collect();
    std::fs::write(path, png::file(a.w, a.h, &all, ms))
}

/// The memory of the picture chip
#[derive(Default)]
pub struct Chip {
    pics: BTreeMap<Tex, Pic>,
    /// Those that a page has made, and whether their points can be clear
    made: BTreeMap<Tex, bool>,
    meshes: BTreeMap<Tex, solid::Mesh>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Load {
    pub triangles: u32,
    pub orders: u32,
    pub corners: u32,
    pub points: u32,
}
const PAGE: usize = 256;

impl Chip {
    pub fn new() -> Chip {
        Chip::default()
    }
    pub fn load(&mut self, number: u16, g: &Group) {
        self.unload(number);
        for (i, t) in g.entries.iter().enumerate() {
            let tex = Tex::asset(number, i as u16);
            if let Some(s) = g.solid(i) {
                self.meshes.insert(tex, solid::Mesh::read(&s));
            } else {
                self.pics.insert(tex, Pic::read(t, g.bytes(t)));
            }
        }
    }
    pub fn unload(&mut self, number: u16) {
        let ours = |t: &Tex| t.split().is_some_and(|(g, _)| g == number);
        self.pics.retain(|t, _| !ours(t));
        self.meshes.retain(|t, _| !ours(t));
    }
    pub fn upload(&mut self, u: &Upload) {
        match &u.what {
            ft_draw::Fill::Letters { x, y, w, h, rows } => {
                let page = self.pics.entry(u.tex).or_insert_with(|| Pic::empty(PAGE, false));
                for (i, a) in rows.iter().take(*w as usize * *h as usize).enumerate() {
                    let (px, py) = (*x as usize + i % *w as usize, *y as usize + i / *w as usize);
                    assert!(px < PAGE && py < PAGE, "letters beyond the page");
                    page.levels[0].points[py * PAGE + px][3] = *a;
                }
            }
            ft_draw::Fill::Tiles(d) => {
                let side = (d.len() / 2).isqrt();
                assert!(side.is_power_of_two() && 2 * side * side == d.len(), "a cover is a square");
                let mut levels = vec![Level::read(3, side, side, d)];
                while levels[levels.len() - 1].w > 8 {
                    levels.push(levels[levels.len() - 1].half());
                }
                self.pics.insert(u.tex, Pic { levels, smooth: true, ..Pic::default() });
            }
            ft_draw::Fill::Make { w, h, clear, smooth } => {
                assert!([w, h].iter().all(|v| v.is_power_of_two() && (8..=1024).contains(*v)), "sides of a picture");
                let (w, h) = (*w as usize, *h as usize);
                let points = vec![[0, 0, 0, if *clear { 0 } else { 255 }]; w * h];
                self.made.insert(u.tex, *clear);
                self.pics
                    .insert(u.tex, Pic { levels: vec![Level { w, h, points }], smooth: *smooth, ..Pic::default() });
            }
            ft_draw::Fill::Part { x, y, w, h, tiles } => {
                let clear = *self.made.get(&u.tex).expect("a part of a picture that was never made");
                let to = &mut self.pics.get_mut(&u.tex).expect("it is there if it was made").levels[0];
                let [x, y, w, h] = [*x, *y, *w, *h].map(|v| v as usize);
                assert!((x | y | w | h) % 8 == 0 && x + w <= to.w && y + h <= to.h, "a part beyond its picture");
                assert_eq!(tiles.len(), 2 * w * h, "tiles of a part");
                let part = Level::read(if clear { 2 } else { 3 }, w, h, tiles);
                for (i, row) in part.points.chunks_exact(w.max(1)).enumerate() {
                    let at = (y + i) * to.w + x;
                    to.points[at..at + w].copy_from_slice(row);
                }
            }
            ft_draw::Fill::Drop => {
                self.made.remove(&u.tex);
                self.pics.remove(&u.tex);
            }
        }
    }
    /// For pictures that do not come out of a file
    pub fn set(&mut self, tex: Tex, p: Pic) {
        self.pics.insert(tex, p);
    }
    /// Textures and meshes that a list needs and that are not in memory: the console leaves those orders out.
    pub fn missing(&self, l: &List) -> Vec<Tex> {
        let mut out = Vec::new();
        for c in &l.cmds {
            let (pic, mesh) = match *c {
                Cmd::Tris { tex, .. } => ([tex, Tex::NONE], Tex::NONE),
                Cmd::Mesh { mesh, tex, look, .. } => ([tex, l.looks[look as usize].room], mesh),
                _ => continue,
            };
            out.extend(pic.into_iter().filter(|t| *t != Tex::NONE && !self.pics.contains_key(t)));
            out.extend(Some(mesh).filter(|t| *t != Tex::NONE && !self.meshes.contains_key(t)));
        }
        out.sort();
        out.dedup();
        out
    }
    /// `eye`: 0 flat, -1 left, 1 right, times the strength of the depth
    pub fn draw(&self, l: &List, w: usize, h: usize, eye: f32) -> Image {
        let c = self.paint(l, w, h, eye);
        Image { w, h, rgb: c.rgba.iter().flat_map(|p| [p[0], p[1], p[2]]).collect() }
    }
    /// The physical columns of the upper panel, for a flat 400-unit page.
    pub fn wide(&self, l: &List) -> Image {
        assert!(l.cameras.is_empty());
        let c = self.paint_x(l, 800, 240, 0., 2);
        Image { w: 800, h: 240, rgb: c.rgba.iter().flat_map(|p| [p[0], p[1], p[2]]).collect() }
    }
    /// What the left and the right eye see. For two pictures beside each other: `Image::beside`, moving: `save_moving`.
    pub fn eyes(&self, l: &List, w: usize, h: usize, depth: f32) -> [Image; 2] {
        [self.draw(l, w, h, -depth), self.draw(l, w, h, depth)]
    }
    /// Left and right picture beside each other
    pub fn pair(&self, l: &List, w: usize, h: usize, depth: f32) -> Image {
        Image::beside(&self.eyes(l, w, h, depth), 8)
    }
    /// How much work the list is for the console: triangles, orders, corners, points filled (for one eye)
    pub fn count(&self, l: &List) -> Load {
        self.count_on(l, 400)
    }
    /// The same on a screen so wide: what a list paints beside the lower one, which has 320, costs nothing
    pub fn count_on(&self, l: &List, w: usize) -> Load {
        let mut n = Load { points: self.paint(l, w, 240, 0.0).filled as u32, ..Load::default() };
        for c in &l.cmds {
            let corners = match *c {
                Cmd::Tris { count, .. } => count,
                Cmd::Mesh { mesh, part, .. } => {
                    self.meshes.get(&mesh).and_then(|m| m.numbers.get(part as usize)).map_or(0, |n| n.len() as u32)
                }
                _ => continue,
            };
            n.orders += 1;
            n.corners += corners;
            n.triangles += corners / 3;
        }
        n
    }
    fn paint(&self, l: &List, w: usize, h: usize, eye: f32) -> Canvas {
        self.paint_x(l, w, h, eye, 1)
    }
    fn paint_x(&self, l: &List, w: usize, h: usize, eye: f32, columns: i32) -> Canvas {
        let mut to = Canvas::new(w, h, l.ground.0);
        let mut camera = None;
        for c in &l.cmds {
            match *c {
                Cmd::Tris { tex, blend, first, count } => {
                    // the right eye looks through a lens of its own
                    let own = (tex == Tex::EYE && eye > 0.0).then(|| self.pics.get(&Tex::EYE_RIGHT)).flatten();
                    let pic = own.or_else(|| self.pics.get(&tex));
                    if pic.is_some() || tex == Tex::NONE {
                        for t in l.verts[first as usize..][..count as usize].as_chunks::<3>().0 {
                            flat(&mut to, pic, blend, [&t[0], &t[1], &t[2]], eye, columns);
                        }
                    }
                }
                Cmd::Clip(r) => {
                    let all = [0, 0, w as i32, h as i32];
                    to.clip = r.map_or(all, |r| {
                        let (x, y) = (r.x as i32, r.y as i32);
                        [x * columns, y, ((x + r.w as i32) * columns).min(all[2]), (y + r.h as i32).min(all[3])]
                    });
                }
                Cmd::Camera(i) => {
                    camera = l.cameras.get(i as usize);
                    to.depth.fill(0);
                }
                Cmd::Mesh { mesh, part, tex, look, at, tint } => {
                    let (Some(camera), Some(mesh)) = (camera, self.meshes.get(&mesh)) else { continue };
                    let look = &l.looks[look as usize];
                    let (skin, room) = (self.pics.get(&tex), self.pics.get(&look.room));
                    if skin.is_some() || tex == Tex::NONE {
                        let s = solid::Scene { camera, at: &l.mats[at as usize], look, tint, eye, skin, room };
                        mesh.draw(&mut to, part as usize, &s);
                    }
                }
            }
        }
        to
    }
}

fn flat(to: &mut Canvas, pic: Option<&Pic>, blend: Blend, v: [&Vtx; 3], eye: f32, columns: i32) {
    let step = |z: i16| (eye * z as f32 / 2.0).round() as i32;
    let at = v.map(|v| [(v.x as i32 + step(v.z)) * columns, v.y as i32]);
    let lod = pic.map_or(0, |p| p.lod(at, v.map(|v| [v.u as f32 / 16.0, v.v as f32 / 16.0])));
    let plain = v[0].rgba == v[1].rgba && v[1].rgba == v[2].rgba;
    let (u, w) = (v.map(|v| v.u as f64 * 16.0), v.map(|v| v.v as f64 * 16.0));
    // a value that should be whole must not end up just below
    const EPS: f64 = 1e-6;
    to.cover(at, |to, i, s| {
        let between = |a: [f64; 3]| s[0] * a[0] + s[1] * a[1] + s[2] * a[2];
        let mut c = if plain {
            v[0].rgba
        } else {
            std::array::from_fn(|j| (between(v.map(|v| v.rgba[j] as f64)) + 0.5 + EPS) as u8)
        };
        if let Some(p) = pic {
            let texel = |v| {
                let q = (between(v) + EPS).floor() as i64;
                if columns == 2 && p.no_colour {
                    (q & !255) + 128
                } else {
                    q
                }
            };
            let t = p.at(texel(u), texel(w), lod);
            for j in if p.no_colour { 3..4 } else { 0..4 } {
                c[j] = (c[j] as u32 * t[j] as u32 / 255) as u8;
            }
        }
        to.mix(i, c, Mix::Flat(blend));
    });
}
