// SPDX-License-Identifier: MIT
//! Solid things: the vertex shader, the light and the combiner of the console, as written down in `ft_draw::list`.
use crate::raster::{Canvas, Mix};
use crate::texture::{Pic, Point};
use ft_draw::{asset, light, Blend, Camera, Look, Mat};

/// What the vertex shader hands on, in the order: colour 4, texture 2, room 2, normal as a turn 3, way to the eye 3
const N: usize = 14;
#[derive(Clone, Copy)]
struct Corner {
    clip: [f32; 4],
    v: [f32; N],
}
pub struct Mesh {
    corners: Vec<asset::Corner>,
    pub numbers: [Vec<u16>; 2],
}
pub struct Scene<'a> {
    pub camera: &'a Camera,
    pub at: &'a Mat,
    pub look: &'a Look,
    pub tint: Point,
    pub eye: f32,
    pub skin: Option<&'a Pic>,
    pub room: Option<&'a Pic>,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(a: [f32; 3]) -> [f32; 3] {
    let n = dot(a, a).sqrt().max(1e-12);
    a.map(|v| v / n)
}

impl Mesh {
    pub fn read(s: &asset::Solid) -> Mesh {
        let corner = |b: &[u8; asset::CORNER]| {
            let v = b.as_chunks::<4>().0;
            let f = |i: usize| f32::from_le_bytes(v[i]);
            asset::Corner { at: [f(0), f(1), f(2)], normal: [f(3), f(4), f(5)], uv: [f(6), f(7)], rgba: v[8] }
        };
        let numbers = |b: &[u8]| b.as_chunks().0.iter().map(|&c| u16::from_le_bytes(c)).collect();
        Mesh { corners: s.corners.as_chunks().0.iter().map(corner).collect(), numbers: s.numbers.map(numbers) }
    }
    pub fn draw(&self, to: &mut Canvas, part: usize, s: &Scene) {
        let Some(numbers) = self.numbers.get(part) else { return };
        let mv = s.camera.view * *s.at;
        let f = 1.0 / (s.camera.fov / 2.0).tan();
        let across = f * to.h as f32 / to.w as f32;
        let step = s.eye * s.camera.eyes / 2.0;
        let corners: Vec<Corner> = self.corners.iter().map(|c| shade_corner(c, &mv, s, [across, f, step])).collect();
        let light = Light::new(s.look, part == 1);
        for t in numbers.as_chunks::<3>().0 {
            let mut t = t.map(|n| corners[n as usize]);
            // Both q and -q are the same turn. The chip takes the one that is nearer to that of the first corner.
            let turn = |c: &Corner| [c.v[8], c.v[9], c.v[10]];
            for i in [1, 2] {
                if dot(turn(&t[0]), turn(&t[i])) < 0.0 {
                    t[i].v[8..11].iter_mut().for_each(|v| *v = -*v);
                }
            }
            let mut whole = t.to_vec();
            // in front of the near plane, and behind the far one
            for side in [|c: &Corner| c.clip[2] + c.clip[3], |c: &Corner| -c.clip[2]] {
                whole = cut(&whole, side);
            }
            for i in 2..whole.len() {
                triangle(to, &[whole[0], whole[i - 1], whole[i]], part, s, &light);
            }
        }
    }
}
/// Keeps the part of the outline where `side` is not negative.
fn cut(p: &[Corner], side: fn(&Corner) -> f32) -> Vec<Corner> {
    let mut out = Vec::with_capacity(p.len() + 1);
    for (i, a) in p.iter().enumerate() {
        let b = &p[(i + 1) % p.len()];
        let (da, db) = (side(a), side(b));
        if da >= 0.0 {
            out.push(*a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            let between = |a: f32, b: f32| a + (b - a) * t;
            out.push(Corner {
                clip: std::array::from_fn(|i| between(a.clip[i], b.clip[i])),
                v: std::array::from_fn(|i| between(a.v[i], b.v[i])),
            });
        }
    }
    out
}
/// The vertex shader
fn shade_corner(c: &asset::Corner, mv: &Mat, s: &Scene, [across, f, step]: [f32; 3]) -> Corner {
    let p = mv.point(c.at);
    let n = unit(mv.direction(c.normal));
    let away = p.map(|v| -v);
    let e = unit(away);
    let k = 2.0 * dot(n, e);
    let h = unit([k * n[0] - e[0], k * n[1] - e[1], k * n[2] - e[2] + 1.0]);
    let half = ((1.0 + n[2]) / 2.0).max(0.0).sqrt();
    let turn = if half > 0.0 { [n[0] / (2.0 * half), n[1] / (2.0 * half), half] } else { [1.0, 0.0, 0.0] };
    let (near, far) = (s.camera.near, s.camera.far);
    let mut v = [0.0; N];
    for i in 0..4 {
        v[i] = c.rgba[i] as f32 / 255.0 * if i < 3 { s.tint[i] as f32 / 255.0 } else { 1.0 };
    }
    v[4..6].copy_from_slice(&c.uv);
    v[6..8].copy_from_slice(&[0.5 + h[0] / 2.0, 0.5 - h[1] / 2.0]);
    v[8..11].copy_from_slice(&turn);
    v[11..14].copy_from_slice(&away);
    let w = -p[2];
    let clip = [across * (p[0] - step + w * step / s.camera.glass), f * p[1], near * (w - far) / (far - near), w];
    Corner { clip, v }
}
/// The light environment
struct Light {
    chip: light::Chip,
    key: [f32; 3],
    fill: [f32; 3],
    both_sides: bool,
}
fn table(t: &[u32; 256], x: f32) -> f32 {
    let at = x * 256.0;
    let i = (at.floor() as usize).min(255);
    let (value, step) = ((t[i] & 0xFFF) as f32 / 4095.0, (t[i] >> 12 & 0x7FF) as f32 / 2047.0);
    value + (at - i as f32) * if t[i] >> 23 & 1 == 1 { -step } else { step }
}
fn eight(v: f32) -> u32 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32
}
impl Light {
    fn new(l: &Look, both_sides: bool) -> Light {
        Light { chip: l.chip(), key: unit(l.key), fill: unit(l.fill), both_sides }
    }
    fn facing(&self, v: f32) -> f32 {
        if self.both_sides {
            v.abs()
        } else {
            v.max(0.0)
        }
    }
    /// Primary colour with the strength of the mirror in the fourth place, and secondary colour
    fn at(&self, n: [f32; 3], to_eye: [f32; 3]) -> ([u32; 4], [u32; 3]) {
        let c = &self.chip;
        let (key, fill) = (self.facing(dot(n, self.key)), self.facing(dot(n, self.fill)));
        let half = unit([0, 1, 2].map(|i| to_eye[i] + self.key[i]));
        let spot = if key > 0.0 { table(&c.highlight, self.facing(dot(n, half))) } else { 0.0 };
        let sum = |i: usize| c.around[i] as f32 + c.key[i] as f32 * key + c.fill[i] as f32 * fill;
        let mirror = eight(table(&c.mirror, self.facing(dot(n, to_eye))));
        let first = [eight(sum(0) / 255.0), eight(sum(1) / 255.0), eight(sum(2) / 255.0), mirror];
        (first, c.spot.map(|v| eight(v as f32 / 255.0 * spot)))
    }
}

const NEAREST: f32 = 0xFF_FFFF as f32;
fn triangle(to: &mut Canvas, c: &[Corner; 3], part: usize, s: &Scene, light: &Light) {
    let (w, h) = (to.w as f32, to.h as f32);
    let place = c.map(|c| {
        let (x, y) = ((c.clip[0] / c.clip[3] + 1.0) * w / 2.0, (1.0 - c.clip[1] / c.clip[3]) * h / 2.0);
        [x, y].map(|v| (v * 16.0).round().clamp(-1e6, 1e6) as i32)
    });
    let [a, b, d] = place.map(|p| p.map(|v| v as i64));
    let area = (b[0] - a[0]) * (d[1] - a[1]) - (d[0] - a[0]) * (b[1] - a[1]);
    // y grows downwards here, so the front has a negative area
    if area == 0 || part == 0 && area > 0 {
        return;
    }
    let iw = c.map(|c| 1.0 / c.clip[3]);
    let z = c.map(|c| -c.clip[2] / c.clip[3]);
    let lod = s.skin.map_or(0, |p| {
        let (tw, th) = (p.levels[0].w as f32, p.levels[0].h as f32);
        p.lod(place, c.map(|c| [c.v[4] * tw, c.v[5] * th]))
    });
    to.cover(place, |to, i, share| {
        let share = share.map(|v| v as f32);
        let depth = share[0] * z[0] + share[1] * z[1] + share[2] * z[2];
        let depth = (depth.clamp(0.0, 1.0) * NEAREST) as u32;
        if depth <= to.depth[i] {
            return;
        }
        let k = [share[0] * iw[0], share[1] * iw[1], share[2] * iw[2]];
        let whole = 1.0 / (k[0] + k[1] + k[2]);
        let v: [f32; N] = std::array::from_fn(|j| (k[0] * c[0].v[j] + k[1] * c[1].v[j] + k[2] * c[2].v[j]) * whole);
        let picture = |p: Option<&Pic>, u: f32, v: f32, none: Point| {
            p.map_or(none, |p| {
                let l = &p.levels[0];
                p.at((u * l.w as f32 * 256.0).floor() as i64, (v * l.h as f32 * 256.0).floor() as i64, lod)
            })
        };
        let corner: [u32; 4] = std::array::from_fn(|j| eight(v[j]));
        let skin = picture(s.skin, v[4], v[5], [255; 4]).map(|v| v as u32);
        let room = picture(s.room, v[6], v[7], [0; 4]).map(|v| v as u32);
        let q = unit([v[8], v[9], v[10]]);
        let n = [2.0 * q[0] * q[2], 2.0 * q[1] * q[2], 2.0 * q[2] * q[2] - 1.0];
        let (first, second) = light.at(n, unit([v[11], v[12], v[13]]));
        let opacity = s.tint[3] as u32;
        let base: [u32; 3] = std::array::from_fn(|j| {
            let c = if s.skin.is_some_and(|p| p.no_colour) { corner[j] } else { skin[j] * corner[j] / 255 };
            c * first[j] / 255
        });
        if part == 0 {
            let gloss = corner[3];
            let mirror = gloss * first[3] / 255;
            let rgb: [u32; 3] = std::array::from_fn(|j| {
                let c = (base[j] + second[j] * gloss / 255).min(255);
                (c + room[j] * mirror / 255).min(255)
            });
            to.depth[i] = depth;
            to.mix(i, [rgb[0] as u8, rgb[1] as u8, rgb[2] as u8, opacity as u8], Mix::Flat(Blend::Alpha));
        } else {
            let cover = skin[3] * corner[3] / 255;
            let rgb: [u32; 3] = std::array::from_fn(|j| {
                let c = (base[j] * cover / 255 + second[j]).min(255);
                (c + room[j] * first[3] / 255).min(255) * opacity / 255
            });
            let cover = (cover + first[3]).min(255) * opacity / 255;
            to.mix(i, [rgb[0] as u8, rgb[1] as u8, rgb[2] as u8, cover as u8], Mix::Glass);
        }
    });
}
