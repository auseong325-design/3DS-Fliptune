// SPDX-License-Identifier: MIT
//! What one screen shows, in drawing order.
//!
//! # For the renderer
//!
//! `tools/soft` does all of this on the PC and is the reference. Names in capitals are those of libctru and citro3d.
//!
//! **Frame.** Fill the colour with `ground`, the depth with 0 (far). Then the orders of `cmds`, first to last; nothing may change
//! places. Colour RGBA8, depth 24 bits. An order whose texture or mesh is not in memory (group still loading) is left out.
//!
//! **Points.** The middle of the first point of the screen lies at (0.5, 0.5), and so does the middle of the first point of a
//! texture. A picture at a whole place, one point to a point, therefore hits its points exactly, smooth filter or not. A point
//! whose middle lies right on the edge between two neighbours goes to the left or the upper one.
//!
//! **Flat triangles**, `Cmd::Tris`: `C3D_DrawArrays(GPU_TRIANGLES, first, count)` from `verts` with three attributes: 4 x SHORT
//! (x, y, z, 0), 2 x SHORT (u, v), 4 x UNSIGNED_BYTE (red, green, blue, opacity). In the vertex shader:
//! - place = (x / 16 + eye * z / 32, y / 16) through `Mtx_OrthoTilt(0, width, height, 0, 0, 1, ..)`; `eye` is 0 when the picture is
//!   flat, otherwise -1 (left) or 1 (right) times the depth slider. It is the only thing that differs between the eyes.
//! - texture place = (u / (16 * texture width), 1 - v / (16 * texture height)). Our rows count from the top and lie in memory in
//!   that order; the chip counts from the last row.
//!
//! No depth test, no depth written, no culling (`C3D_DepthTest(false, GPU_ALWAYS, GPU_WRITE_COLOR)`).
//! - Stage 0: `GPU_MODULATE(TEXTURE0, PRIMARY_COLOR)`, colour and opacity. `Tex::NONE`: `GPU_REPLACE(PRIMARY_COLOR)`. Textures that
//!   hold only opacity (A8, A4, letters) read as black, so there the colour is `GPU_REPLACE(PRIMARY_COLOR)`.
//! - Stage 1, for `Multiply` alone: colour `GPU_INTERPOLATE(PREVIOUS, CONSTANT = white, PREVIOUS by its opacity)`.
//!
//! | `Blend` | new colour | factors (source, destination), `GPU_BLEND_ADD` |
//! |---|---|---|
//! | `Solid` | s | ONE, ZERO |
//! | `Alpha` | s * a + d * (1 - a) | SRC_ALPHA, ONE_MINUS_SRC_ALPHA |
//! | `Add` | s * a + d | SRC_ALPHA, ONE |
//! | `Multiply` | d * (s * a + 1 - a) | DST_COLOR, ZERO |
//!
//! **Clip.** `C3D_SetScissor(GPU_SCISSOR_NORMAL, ..)`, `None` switches it off. Always whole points, never empty, and inside
//! 400 x 240: on the lower screen it may reach beyond the right edge or lie there altogether. The screen lies on its side, and
//! `Mtx_OrthoTilt` turns both directions round: x0..x1, y0..y1 on a screen of w x h are columns h - y1..h - y0 and rows
//! w - x1..w - x0 for the chip. The clip holds for meshes, too, and is off when a frame begins.
//!
//! **Camera.** Eye space is `view * world`, right-handed, looking along -z. With f = 1 / tan(fov / 2), a = width / height,
//! s = eye * eyes / 2:
//! ```text
//! clip.x = f / a * (x - s - z * s / glass)      clip.w = -z
//! clip.y = f * y                                clip.z = -w at `near`, 0 at `far`
//! ```
//! (`Mtx_PerspStereoTilt` with its unlucky screen distance taken into account, or written out.) A thing at the distance `glass`
//! has the same place for both eyes. What is drawn after a new camera covers all that came before it. Clearing the depth again
//! in the middle of a frame costs a break; giving camera k of 8 its own part of the depth does the same for nothing:
//! `C3D_DepthMap(true, -1/8.f, k/8.f)`.
//!
//! **Meshes**, `Cmd::Mesh`: corners as in `asset::Corner` (3 + 3 + 2 x FLOAT, 4 x UNSIGNED_BYTE, 36 bytes), numbers from
//! `asset::Solid`. Front faces are counter-clockwise. Matrix = view * mats[at]. In the vertex shader, with p = place in eye space,
//! n = normal turned into eye space (no translation), length 1:
//! - colour = corner colour with red, green and blue times `tint`; the fourth value stays as it is
//! - texture place 0 = (u, 1 - v)
//! - texture place 1, the room: e = -p / |p|; r = 2 * (n.e) * n - e; h = r + (0, 0, 1), length 1; place = (0.5 + h.x / 2,
//!   0.5 + h.y / 2). The way from the eye counts, so that a reflection wanders over a flat pane.
//! - `normalquat`: c = sqrt((1 + n.z) / 2); (n.x / 2c, n.y / 2c, c, 0), and (1, 0, 0, 0) when n.z is -1. Of q and -q, which
//!   mean the same, the chip itself takes the one that is nearer to that of the first corner of the triangle.
//! - `view` = -p. The step between the eyes is not in p: both eyes see the light on the same spot.
//!
//! Light (one `C3D_LightEnv` for each `Look`, two lights): `Look::chip` has all numbers ready. Diffuse as given, material white,
//! specular 0 = key colour * shine for the key light and none for the other. `C3D_LightEnvLut(D0, NH, false, highlight)`,
//! `C3D_LightEnvLut(FR, NV, false, mirror)`, `C3D_LightEnvFresnel(GPU_PRI_ALPHA_FRESNEL)`, `C3D_LightEnvClampHighlights(true)`.
//! `C3D_LightPosition` with the direction, length 1, and w = 0. For part 1 `C3D_LightTwoSideDiffuse(true)`: glass is seen from
//! behind, too. citro3d cuts colours off when it makes 8 bits of them: hand over (n + 0.5) / 255. The tables D0 and FR together
//! fit into one cycle for each light (`GPU_LIGHT_ENV_LAYER_CONFIG` 3, which citro3d finds by itself).
//!
//! Part 0, opaque: `C3D_CullFace(GPU_CULL_BACK_CCW)`, `C3D_DepthTest(true, GPU_GREATER, GPU_WRITE_ALL)`, blending as `Alpha`.
//! | stage | colour | opacity |
//! |---|---|---|
//! | 0 | MODULATE(TEXTURE0, PRIMARY) | MODULATE(PRIMARY, FRAGMENT_PRIMARY) |
//! | 1 | MODULATE(PREVIOUS, FRAGMENT_PRIMARY) | REPLACE(PREVIOUS) |
//! | 2 | MULTIPLY_ADD(FRAGMENT_SECONDARY, PRIMARY by its opacity, PREVIOUS) | REPLACE(PREVIOUS) |
//! | 3 | MULTIPLY_ADD(TEXTURE1, PREVIOUS by its opacity, PREVIOUS) | REPLACE(CONSTANT = opacity of `tint`) |
//!
//! Part 1, glass: no culling, `C3D_DepthTest(true, GPU_GREATER, GPU_WRITE_COLOR)`, factors ONE, ONE_MINUS_SRC_ALPHA (what shines on
//! glass stays bright however thin the glass is).
//! | stage | colour | opacity |
//! |---|---|---|
//! | 0 | MODULATE(TEXTURE0, PRIMARY) | MODULATE(TEXTURE0, PRIMARY) |
//! | 1 | MODULATE(PREVIOUS, FRAGMENT_PRIMARY) | REPLACE(PREVIOUS) |
//! | 2 | MODULATE(PREVIOUS, PREVIOUS by its opacity) | REPLACE(PREVIOUS) |
//! | 3 | ADD(PREVIOUS, FRAGMENT_SECONDARY) | ADD(PREVIOUS, FRAGMENT_PRIMARY) |
//! | 4 | MULTIPLY_ADD(TEXTURE1, FRAGMENT_PRIMARY by its opacity, PREVIOUS) | REPLACE(PREVIOUS) |
//! | 5 | MODULATE(PREVIOUS, CONSTANT by its opacity) | MODULATE(PREVIOUS, CONSTANT = opacity of `tint`) |
//!
//! `tex` = `Tex::NONE`: stage 0 takes PRIMARY alone, and so does its colour when `tex` holds only opacity. `room` = `Tex::NONE`:
//! TEXTURE1 counts as black.
//!
//! **Textures.** 8x8 tiles from left to right, top to bottom; inside a tile the points in Z order (x, y, x, y, ... from the
//! lowest bit up), first row at the top: what `ft_image::tile` and `tools/pack.py` write, so files go to the chip as they are.
//! ETC1: four blocks to a tile (left to right, top to bottom), 8 bytes each, opacity (8 bytes) before the colour. Smooth:
//! `GPU_LINEAR`, else `GPU_NEAREST`; clamped at the edge unless a flag says wrap; with smaller copies `GPU_LINEAR` between them.
//! Pages of letters are 256x256, opacity only, smooth. Covers are RGB565, smooth; the renderer makes their smaller copies itself
//! (the mean of each four points), so a cover may be drawn at any size.
use crate::{Mat, Nine, Rect, Rgba, Sprite, Tex};
use alloc::vec::Vec;

/// A corner of a triangle. 16 bytes, read by the picture chip as they are. Aligned, so that a whole corner is moved at once.
#[repr(C, align(4))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vtx {
    /// 1/16 of a point
    pub x: i16,
    pub y: i16,
    /// Behind the glass, 1/16 of a point
    pub z: i16,
    pub pad: i16,
    /// Place in the texture, 1/16 of its points
    pub u: i16,
    pub v: i16,
    pub rgba: [u8; 4],
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Blend {
    /// Covers what is behind. The fastest: use it for backgrounds.
    Solid,
    #[default]
    Alpha,
    /// Light on top
    Add,
    /// Darkens: shadows, tinted glass
    Multiply,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// `count` corners from `first` on, three for each triangle: picture times corner colour
    Tris {
        tex: Tex,
        blend: Blend,
        first: u32,
        count: u32,
    },
    Clip(Option<Rect>),
    /// For all meshes that follow. Clears the depth.
    Camera(u16),
    /// A solid thing. `part` 0 is the opaque part, 1 the glass, drawn later and without depth.
    Mesh {
        mesh: Tex,
        part: u8,
        tex: Tex,
        look: u16,
        at: u16,
        tint: [u8; 4],
    },
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// From the world to the eye; the eye looks along -z
    pub view: Mat,
    /// Opening from bottom to top, radians
    pub fov: f32,
    pub near: f32,
    pub far: f32,
    /// Distance of what lies exactly on the glass
    pub glass: f32,
    /// Distance between the eyes in units of the world, with the depth slider at the top
    pub eyes: f32,
}

pub struct List {
    pub verts: Vec<Vtx>,
    pub cmds: Vec<Cmd>,
    pub cameras: Vec<Camera>,
    pub looks: Vec<crate::Look>,
    pub mats: Vec<Mat>,
    /// Colour under everything
    pub ground: Rgba,
    /// A flat page that wants twice the samples across, still in 400-point units.
    pub wide: bool,
    blend: Blend,
    /// The clip that is wanted and the one the orders have got to
    clip: Option<Rect>,
    set: Option<Rect>,
    stale: bool,
    /// What can be seen: left, top, right, bottom in 1/16 of a point
    seen: [i32; 4],
    /// The same without a clip
    all: [i32; 4],
    /// What is turned round and above which height: see `turn`
    turned: Option<(f32, f32)>,
}
/// The larger of the two screens
const ALL: [i32; 4] = [0, 0, 400 * 16, 240 * 16];
/// An empty clip: everything ends to the left of it.
const NOTHING: [i32; 4] = [1 << 24, 0, 0, 0];

impl Default for List {
    fn default() -> List {
        List {
            verts: Vec::new(),
            cmds: Vec::new(),
            cameras: Vec::new(),
            looks: Vec::new(),
            mats: Vec::new(),
            ground: Rgba::BLACK,
            wide: false,
            blend: Blend::Alpha,
            clip: None,
            set: None,
            stale: false,
            seen: ALL,
            all: ALL,
            turned: None,
        }
    }
}

fn mirrored(v: Vtx, sum: Option<i32>) -> Vtx {
    sum.map_or(v, |sum| Vtx { x: (sum - v.x as i32) as i16, ..v })
}
/// 1/16 of a point, rounded; what does not fit into a corner stays at the end of its range. No call, no branch for the usual.
pub(crate) fn fix(v: f32) -> i32 {
    ((v * 16.0 + 65536.5) as i32).saturating_sub(65536).clamp(i16::MIN as i32, i16::MAX as i32)
}

/// A length in the texture as it is on the screen. The console divides in software, so not for the usual scales.
fn on_screen(v: i32, scale: u8) -> i32 {
    match scale {
        0 | 1 => v,
        2 => v >> 1,
        k => v / k as i32,
    }
}

/// One direction of a `Nine`: where its three parts begin and end on the screen and in the texture, in 1/16 of a point.
struct Parts {
    at: [i32; 4],
    tex: [i32; 4],
    /// The middle part in the texture, its width on the screen, and how often it is laid
    middle: [i32; 2],
    step: i32,
    n: i32,
    /// Points of the texture on one point of the screen; 0 when the middle stretches
    scale: i32,
}
impl Parts {
    fn new(from: f32, size: f32, tex: u16, len: u16, edge: (f32, f32), shrink: f32, n: &Nine) -> Parts {
        let scale = n.sprite.scale.max(1) as i32;
        let at = [fix(from), fix(from + edge.0 * shrink), fix(from + size - edge.1 * shrink), fix(from + size)];
        let (t0, t3) = (tex as i32 * 16, (tex as i32 + len as i32) * 16);
        let tex = [t0, t0 + edge.0 as i32 * scale * 16, t3 - edge.1 as i32 * scale * 16, t3];
        let mut middle = [tex[1], tex[2]];
        let (step, room) = (on_screen(tex[2] - tex[1], n.sprite.scale), at[2] - at[1]);
        // one point laid again and again is the same as one that stretches
        if n.repeat && step > 16 {
            return Parts { at, tex, middle, step, n: (room + step - 1) / step, scale };
        }
        between_centres(&mut middle, room * scale);
        Parts { at, tex, middle, step: room, n: (room > 0) as i32, scale: 0 }
    }
    /// Part `i` of `n + 2`: from, to on the screen, from, to in the texture
    fn part(&self, i: i32) -> [i32; 4] {
        let [a0, a1, a2, a3] = self.at;
        let [t0, t1, t2, t3] = self.tex;
        if i == 0 {
            return [a0, a1, t0, t1];
        }
        if i > self.n {
            return [a2, a3, t2, t3];
        }
        let from = a1 + (i - 1) * self.step;
        let to = (from + self.step).min(a2);
        let [m1, m2] = self.middle;
        [from, to, m1, if self.scale > 0 { m1 + (to - from) * self.scale } else { m2 }]
    }
}
/// Something that is drawn larger than it is reads from the middle of its first point to the middle of its last. Otherwise the
/// smooth filter would draw its neighbours on the page into its edges.
fn between_centres(t: &mut [i32], room: i32) {
    if room > t[1] - t[0] && t[1] - t[0] >= 16 {
        t[0] += 8;
        t[1] -= 8;
    }
}

/// Drawing. Calls with the same texture and blending that follow each other become one order for the picture chip, so draw
/// things that share a texture together. What lies outside the clip costs next to nothing. Places reach from -2047 to 2047 points.
#[allow(clippy::too_many_arguments)]
impl List {
    pub fn clear(&mut self, ground: Rgba) {
        self.verts.clear();
        self.cmds.clear();
        self.cameras.clear();
        self.looks.clear();
        self.mats.clear();
        self.ground = ground;
        self.wide = false;
        self.blend = Blend::Alpha;
        self.clip = None;
        self.set = None;
        self.stale = false;
        self.seen = ALL;
        self.all = ALL;
        self.turned = None;
    }
    /// For languages that are read from the right: what follows changes sides. A thing from `x` to `x + w` is drawn from
    /// `sum - x - w` on, so `sum` is the left edge of the field that is turned round and its right edge. Places are given as if
    /// nothing had happened, those of clips too.
    /// - Pictures and letters come to their new place and stay as they are: a cover, a sign and a word cannot be mirrored.
    /// - Paper that grows with its place (`nine`) and plain shapes are mirrored: what sticks out on one side sticks out on the other.
    /// - Meshes stay where they are.
    pub fn turn(&mut self, sum: Option<f32>) {
        self.turn_above(sum, f32::INFINITY);
    }
    /// The same, and what has its middle below `y` stays as it is: the line for the place in a song runs to the right everywhere.
    pub fn turn_above(&mut self, sum: Option<f32>, y: f32) {
        self.turned = sum.map(|sum| (sum, y));
    }
    /// Puts another turn in its place and gives back the one before.
    pub(crate) fn keep_turn(&mut self, turned: Option<(f32, f32)>) -> Option<(f32, f32)> {
        core::mem::replace(&mut self.turned, turned)
    }
    /// The sum for something whose middle lies at `y`, if it changes sides
    pub fn turns_at(&self, y: f32) -> Option<f32> {
        self.turned.filter(|t| y < t.1).map(|t| t.0)
    }
    /// `r` where it is on the screen
    pub fn place(&self, r: Rect) -> Rect {
        self.turns_at(r.y + r.h / 2.0).map_or(r, |sum| r.turned(sum))
    }
    /// What was drawn since order `from` a second time where it lies in `r`, mirrored there: a ground with places for things that
    /// have changed sides. `r` has whole points. Afterwards there is no clip.
    pub fn reflect(&mut self, from: usize, r: Rect) {
        let (sum, all) = (Some(fix(2.0 * r.x + r.w)), self.cmds.len());
        self.clip(Some(r));
        for i in from.min(all)..all {
            let Cmd::Tris { tex, blend, first, count } = self.cmds[i] else { continue };
            let (first, end) = (first as usize, (first + count) as usize);
            for k in (first..end).step_by(3) {
                let piece = [self.verts[k], self.verts[k + 1], self.verts[k + 2]].map(|v| mirrored(v, sum));
                let xs = piece.map(|v| v.x as i32);
                let ys = piece.map(|v| v.y as i32);
                let [l, r] = [xs[0].min(xs[1]).min(xs[2]), xs[0].max(xs[1]).max(xs[2])];
                let [t, b] = [ys[0].min(ys[1]).min(ys[2]), ys[0].max(ys[1]).max(ys[2])];
                if self.hidden(l, t, r, b, 0) || self.verts.try_reserve(3).is_err() || self.cmds.try_reserve(2).is_err()
                {
                    continue;
                }
                self.begin(tex, blend, 3);
                self.verts.extend(piece);
            }
        }
        self.clip(None);
    }
    /// An empty list for a console that is held on its side: places are 240 points wide and up to 400 high. It is not shown
    /// itself but laid with `lay_upright`.
    pub fn upright(&mut self) {
        self.clear(Rgba::BLACK);
        self.all = [0, 0, 240 * 16, 400 * 16];
        self.seen = self.all;
    }
    /// From now on only what lies in `r` is drawn; its edges are moved to whole points. Replaces the clip before.
    pub fn clip(&mut self, r: Option<Rect>) {
        let r = r.map(|r| self.place(r));
        self.seen = self.all;
        let (wide, high) = (self.all[2] / 16, self.all[3] / 16);
        self.clip = r.map(|r| {
            let whole = |v: f32, most: i32| ((fix(v) + 8) >> 4).clamp(0, most);
            let (x0, y0) = (whole(r.x, wide), whole(r.y, high));
            let (x1, y1) = (whole(r.x + r.w, wide).max(x0), whole(r.y + r.h, high).max(y0));
            self.seen = if x0 < x1 && y0 < y1 { [x0 * 16, y0 * 16, x1 * 16, y1 * 16] } else { NOTHING };
            Rect::new(x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32)
        });
        self.stale = self.clip != self.set;
    }
    /// The box in 1/16 of a point does not touch what can be seen, with either eye.
    pub(crate) fn hidden(&self, x0: i32, y0: i32, x1: i32, y1: i32, z: i32) -> bool {
        let [l, t, r, b] = self.seen;
        let m = (z.abs() + 1) >> 1;
        x1 + m <= l || x0 - m >= r || y1 <= t || y0 >= b
    }
    /// How many points of something from `x0` to `x1` lie beyond an edge that it crosses. 0: all of it is seen, or nothing
    pub(crate) fn over(&self, (x0, x1): (i32, i32), (y0, y1): (i32, i32)) -> i32 {
        let [l, t, r, b] = self.seen;
        if x1 <= l || x0 >= r || y1 <= t || y0 >= b {
            return 0;
        }
        ((l - x0).max(x1 - r).max(0) + 15) / 16
    }
    pub(crate) fn is_out(&self, r: Rect) -> bool {
        let at = |v: f32| (v * 16.0) as i32;
        self.hidden(at(r.x), at(r.y) - 256, at(r.x + r.w), at(r.y + r.h) + 512, 0)
    }
    /// Lays `new` over everything here, `t` from 0 to 1 of it to be seen. What was drawn as `Solid` lets the old picture through
    /// meanwhile. The ground of `new` is not taken over. Afterwards there is no clip.
    pub fn lay(&mut self, new: &List, t: f32) {
        let part = (t.clamp(0.0, 1.0) * 256.0) as u32;
        let faint = |[r, g, b, a]: [u8; 4]| [r, g, b, ((a as u32 * part) >> 8) as u8];
        // without room for all of it the old picture stays alone for this moment
        let room = self.verts.try_reserve(new.verts.len()).is_ok()
            && self.cmds.try_reserve(new.cmds.len() + 2).is_ok()
            && self.mats.try_reserve(new.mats.len()).is_ok()
            && self.looks.try_reserve(new.looks.len()).is_ok()
            && self.cameras.try_reserve(new.cameras.len()).is_ok();
        if !room {
            return;
        }
        let corners = self.verts.len() as u32;
        let (cameras, looks, mats) = (self.cameras.len() as u16, self.looks.len() as u16, self.mats.len() as u16);
        // Copy each vertex once. Only alpha changes during a page transition.
        self.verts.extend_from_slice(&new.verts);
        if part != 256 {
            for v in &mut self.verts[corners as usize..] {
                v.rgba[3] = ((u32::from(v.rgba[3]) * part) >> 8) as u8;
            }
        }
        self.cameras.extend_from_slice(&new.cameras);
        self.looks.extend_from_slice(&new.looks);
        self.mats.extend_from_slice(&new.mats);
        self.cmds.push(Cmd::Clip(None));
        self.cmds.extend(new.cmds.iter().map(|c| match *c {
            Cmd::Tris { tex, blend, first, count } => {
                let blend = if blend == Blend::Solid { Blend::Alpha } else { blend };
                Cmd::Tris { tex, blend, first: first + corners, count }
            }
            Cmd::Camera(i) => Cmd::Camera(i + cameras),
            Cmd::Mesh { mesh, part, tex, look, at, tint } => {
                Cmd::Mesh { mesh, part, tex, look: look + looks, at: at + mats, tint: faint(tint) }
            }
            clip => clip,
        }));
        self.cmds.push(Cmd::Clip(None));
        self.set = None;
        self.clip(None);
    }
    /// Lays a list that was begun with `upright` over everything here, turned for a screen that is `wide` points wide. `right`:
    /// the console is turned clockwise, its upper screen lies on the right.
    pub fn lay_upright(&mut self, new: &List, right: bool, wide: f32) {
        let (from, orders, wide) = (self.verts.len(), self.cmds.len(), fix(wide) as i16);
        self.lay(new, 1.0);
        for v in &mut self.verts[from..] {
            (v.x, v.y) = if right { (v.y, 240 * 16 - v.x) } else { (wide - v.y, v.x) };
            v.z = 0;
        }
        for c in &mut self.cmds[orders..] {
            if let Cmd::Clip(Some(r)) = c {
                let wide = wide as f32 / 16.0;
                let (x, y) = if right { (r.y, 240.0 - r.x - r.w) } else { (wide - r.y - r.h, r.x) };
                *r = Rect::new(x, y, r.h, r.w);
            }
        }
    }
    /// Everything here was drawn by a page `level` pages above the first one: it means its own pictures (`Tex::raised`).
    pub fn raise(&mut self, level: u16) {
        for c in self.cmds.iter_mut().filter(|_| level > 0) {
            if let Cmd::Tris { tex, .. } | Cmd::Mesh { tex, .. } = c {
                *tex = tex.raised(level);
            }
        }
    }
    /// The page of letters that the last order drew from: more of them cost no new order
    pub(crate) fn letters(&self) -> Option<Tex> {
        match self.cmds.last() {
            Some(&Cmd::Tris { tex, blend: Blend::Alpha, .. }) if !self.stale && (1..=8).contains(&tex.0) => Some(tex),
            _ => None,
        }
    }
    fn hand_over_clip(&mut self) {
        if self.stale {
            self.stale = false;
            self.set = self.clip;
            self.cmds.push(Cmd::Clip(self.clip));
        }
    }
    /// Two triangles with the corners top left, top right, bottom left, bottom right: for the last order if it is of the same
    /// kind, otherwise for a new one. A list may be larger than what is left of the memory: then something is missing in the
    /// picture, and the music goes on.
    pub(crate) fn put(&mut self, tex: Tex, blend: Blend, v: &[Vtx; 4]) {
        if self.verts.try_reserve(6).is_err() || self.cmds.try_reserve(2).is_err() {
            return;
        }
        self.begin(tex, blend, 6);
        self.verts.extend([0, 2, 1, 1, 2, 3].iter().map(|&i: &usize| v[i & 3]));
    }
    /// So many corners more with this picture: they go on with the last order, if that is the same. There is room for two orders.
    fn begin(&mut self, tex: Tex, blend: Blend, more: u32) {
        self.hand_over_clip();
        match self.cmds.last_mut() {
            Some(Cmd::Tris { tex: t, blend: b, count, .. }) if *t == tex && *b == blend => *count += more,
            _ => self.cmds.push(Cmd::Tris { tex, blend, first: self.verts.len() as u32, count: more }),
        }
    }
    /// An upright rectangle: `x` and `y` are from, to on the screen, from, to in the texture
    fn flat(&mut self, tex: Tex, mut x: [i32; 4], y: [i32; 4], top: Rgba, bottom: Rgba, z: i32) {
        if self.turned.is_some() {
            if let Some(sum) = self.turns_at((y[0] + y[1]) as f32 / 32.0) {
                [x[0], x[1]] = [fix(sum) - x[1], fix(sum) - x[0]];
            }
        }
        self.upright_piece(tex, x, y, top, bottom, z);
    }
    fn upright_piece(&mut self, tex: Tex, x: [i32; 4], y: [i32; 4], top: Rgba, bottom: Rgba, z: i32) {
        let faint = top.0[3] | bottom.0[3] == 0 && self.blend != Blend::Solid;
        if faint || x[0] >= x[1] || y[0] >= y[1] || self.hidden(x[0], y[0], x[1], y[1], z) {
            return;
        }
        let v = |i: usize, j: usize, c: Rgba| Vtx {
            x: x[i] as i16,
            y: y[j] as i16,
            z: z as i16,
            pad: 0,
            u: x[i + 2] as i16,
            v: y[j + 2] as i16,
            rgba: c.0,
        };
        self.put(tex, self.blend, &[v(0, 0, top), v(1, 0, top), v(0, 1, bottom), v(1, 1, bottom)]);
    }
    pub fn rect(&mut self, r: Rect, c: Rgba, z: f32) {
        self.shade(r, c, c, z);
    }
    /// From one colour above to another below
    pub fn shade(&mut self, r: Rect, top: Rgba, bottom: Rgba, z: f32) {
        let (x, y) = ([fix(r.x), fix(r.x + r.w), 0, 0], [fix(r.y), fix(r.y + r.h), 0, 0]);
        self.flat(Tex::NONE, x, y, top, bottom, fix(z));
    }
    /// Top left corner at (x, y), drawn on whole points when `x` and `y` are whole
    pub fn sprite(&mut self, s: &Sprite, x: f32, y: f32, c: Rgba, z: f32) {
        let place = |v: f32, tex: u16, len: u16| {
            let (a, t, n) = (fix(v), tex as i32 * 16, len as i32 * 16);
            [a, a + on_screen(n, s.scale), t, t + n]
        };
        self.flat(s.tex, place(x, s.x, s.w), place(y, s.y, s.h), c, c, fix(z));
    }
    /// A sign that shows to a side, such as the way into a list: turned round with its field it shows to the other one.
    pub fn sign(&mut self, s: &Sprite, x: f32, y: f32, c: Rgba, z: f32) {
        let (w, h) = s.size();
        let Some(sum) = self.turns_at(y + h / 2.0) else { return self.sprite(s, x, y, c, z) };
        let (from, to, top) = (fix(sum - x - w), fix(sum - x), fix(y));
        let [t0, t1, v0, v1] = [s.x, s.x + s.w, s.y, s.y + s.h].map(|t| t as i32 * 16);
        self.upright_piece(s.tex, [from, to, t1, t0], [top, top + fix(h), v0, v1], c, c, fix(z));
    }
    pub fn stretch(&mut self, s: &Sprite, r: Rect, c: Rgba, z: f32) {
        let place = |v: f32, size: f32, tex: u16, len: u16| {
            let (a, b) = (fix(v), fix(v + size));
            let mut t = [tex as i32 * 16, (tex as i32 + len as i32) * 16];
            between_centres(&mut t, (b - a) * s.scale.max(1) as i32);
            [a, b, t[0], t[1]]
        };
        self.flat(s.tex, place(r.x, r.w, s.x, s.w), place(r.y, r.h, s.y, s.h), c, c, fix(z));
    }
    /// Turned round its middle (radians, clockwise) and scaled; the middle lies at (x, y). The edge has steps unless the
    /// picture ends in a transparent rim; for pictures that fill their rectangle, such as covers, see `card`.
    pub fn turned(&mut self, s: &Sprite, x: f32, y: f32, angle: f32, scale: f32, c: Rgba, z: f32) {
        self.quad(s.tex, self.blend, corners(s, x, y, angle, scale), texels(s), [c; 4], [z; 4]);
    }
    /// The corners keep their size. The middle parts stretch, or repeat without changing their pitch, the last one cut. In a
    /// target smaller than the corners all of them shrink by the same factor.
    pub fn nine(&mut self, n: &Nine, r: Rect, c: Rgba, z: f32) {
        let s = &n.sprite;
        let turned = self.turns_at(r.y + r.h / 2.0).map(fix);
        if s.size() == (r.w, r.h) && turned.is_none() {
            // as large as it was painted: one piece instead of nine
            return self.sprite(s, r.x, r.y, c, z);
        }
        let e = n.edge.map(|v| v as f32);
        let mut shrink = 1.0f32;
        for (have, want) in [(r.w, e[0] + e[2]), (r.h, e[1] + e[3])] {
            if have < want {
                shrink = shrink.min(have.max(0.0) / want);
            }
        }
        let px = Parts::new(r.x, r.w, s.x, s.w, (e[0], e[2]), shrink, n);
        let py = Parts::new(r.y, r.h, s.y, s.h, (e[1], e[3]), shrink, n);
        let z = fix(z);
        let across = |[from, to, t0, t1]: [i32; 4]| match turned {
            Some(sum) => [sum - to, sum - from, t1, t0],
            None => [from, to, t0, t1],
        };
        let [from, to, ..] = across([px.at[0], px.at[3], 0, 0]);
        for j in 0..py.n + 2 {
            let y = py.part(j);
            if self.hidden(from, y[0], to, y[1], z) {
                continue;
            }
            for i in 0..px.n + 2 {
                self.upright_piece(s.tex, across(px.part(i)), y, c, c, z);
            }
        }
    }
    /// Any four corners in the order top left, top right, bottom left, bottom right; `uv` in points of the texture. Flat: for
    /// things in perspective use a mesh.
    pub fn quad(
        &mut self,
        tex: Tex,
        blend: Blend,
        at: [(f32, f32); 4],
        uv: [(f32, f32); 4],
        c: [Rgba; 4],
        z: [f32; 4],
    ) {
        let v: [Vtx; 4] = match self.turns_at((at[0].1 + at[3].1) / 2.0) {
            None => core::array::from_fn(|i| corner(at[i], uv[i], c[i], z[i])),
            // left and right change places, and the picture stays as it is
            Some(sum) => core::array::from_fn(|i| corner((sum - at[i ^ 1].0, at[i ^ 1].1), uv[i], c[i ^ 1], z[i ^ 1])),
        };
        let faint = c.iter().all(|c| c.0[3] == 0) && blend != Blend::Solid;
        if !faint && !self.outside(&v) {
            self.put(tex, blend, &v);
        }
    }
    /// The same for a whole band between two rows of corners (`corner`): cell `i` lies between corner `i` and `i + 1` of both.
    /// Nets, rings and ribbons: every corner is worked out once and not for each of its neighbours.
    pub fn band(&mut self, tex: Tex, blend: Blend, a: &[Vtx], b: &[Vtx]) {
        let sum = self.turned_round(a);
        for (a, b) in a.windows(2).zip(b.windows(2)) {
            let v = [a[0], a[1], b[0], b[1]].map(|v| mirrored(v, sum));
            let faint = v.iter().all(|v| v.rgba[3] == 0) && blend != Blend::Solid;
            if !faint && !self.outside(&v) {
                self.put(tex, blend, &v);
            }
        }
    }
    /// A flat shape with all corners outwards, once round (`corner`): half the work of the quads that it could be put together from.
    pub fn fan(&mut self, tex: Tex, blend: Blend, v: &[Vtx]) {
        let (&[first, .., last], n) = (v, v.len()) else { return };
        let sum = self.turned_round(v);
        let (first, last) = (mirrored(first, sum), mirrored(last, sum));
        let mut on = [first.x as i32, first.y as i32, last.x as i32, last.y as i32, 0];
        for v in v.iter().map(|v| mirrored(*v, sum)) {
            let (x, y) = (v.x as i32, v.y as i32);
            on = [on[0].min(x), on[1].min(y), on[2].max(x), on[3].max(y), on[4].max((v.z as i32).abs())];
        }
        let faint = v.iter().all(|v| v.rgba[3] == 0) && blend != Blend::Solid;
        if n < 3 || faint || self.hidden(on[0], on[1], on[2], on[3], on[4]) {
            return;
        }
        let count = 3 * (n - 2);
        if self.verts.try_reserve(count).is_err() || self.cmds.try_reserve(2).is_err() {
            return;
        }
        self.begin(tex, blend, count as u32);
        // A triangle shares its last corner with the next. Mirror each corner only once.
        let mut previous = mirrored(v[1], sum);
        for &corner in &v[2..] {
            let next = mirrored(corner, sum);
            self.verts.extend_from_slice(&[first, previous, next]);
            previous = next;
        }
    }
    /// The sum in 1/16 of a point for a shape that is made of corners, by the height of its middle
    fn turned_round(&self, v: &[Vtx]) -> Option<i32> {
        self.turned?;
        let (top, bottom) = v.iter().fold((i16::MAX, i16::MIN), |y, v| (y.0.min(v.y), y.1.max(v.y)));
        self.turns_at((top as f32 + bottom as f32) / 32.0).map(fix)
    }
    fn outside(&self, v: &[Vtx; 4]) -> bool {
        // most things can be seen, and then one of two corners says so
        let [l, t, r, b] = self.seen;
        let inside = |v: &Vtx| {
            let (x, y) = (v.x as i32, v.y as i32);
            x > l && x < r && y > t && y < b
        };
        if inside(&v[0]) || inside(&v[3]) {
            return false;
        }
        let (mut l, mut t, mut r, mut b, mut deep) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN, 0);
        for v in v {
            let (x, y) = (v.x as i32, v.y as i32);
            (l, t, r, b) = (l.min(x), t.min(y), r.max(x), b.max(y));
            deep = deep.max((v.z as i32).abs());
        }
        self.hidden(l, t, r, b, deep)
    }
    /// Like `quad` with `Alpha`, and its outline fades over one point: covers and paper that stand askew keep a clean edge.
    /// Upright on whole points it is as sharp as a sprite. Ten triangles instead of two.
    pub fn card(&mut self, tex: Tex, mut at: [(f32, f32); 4], uv: [(f32, f32); 4], c: Rgba, mut z: [f32; 4]) {
        if let Some(sum) = self.turns_at((at[0].1 + at[3].1) / 2.0) {
            (at, z) = (core::array::from_fn(|i| (sum - at[i ^ 1].0, at[i ^ 1].1)), core::array::from_fn(|i| z[i ^ 1]));
        }
        // once round the outline
        const ROUND: [usize; 4] = [0, 1, 3, 2];
        let side = |i: usize| {
            let (a, b) = (at[ROUND[i & 3]], at[ROUND[(i + 1) & 3]]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = libm::sqrtf(dx * dx + dy * dy).max(1e-3);
            (dy / len, -dx / len)
        };
        let n = [side(0), side(1), side(2), side(3)];
        let faces_in = n[0].0 * n[1].1 - n[0].1 * n[1].0 < 0.0;
        let half = if faces_in { -0.5 } else { 0.5 };
        let (mut inner, mut outer) = ([Vtx::default(); 4], [Vtx::default(); 4]);
        for i in 0..4 {
            let (a, b, k) = (n[(i + 3) & 3], n[i], ROUND[i]);
            // where two sides moved by the same distance meet; a very sharp corner is not drawn out further
            let d = half / (1.0 + a.0 * b.0 + a.1 * b.1).max(0.3);
            let (dx, dy) = ((a.0 + b.0) * d, (a.1 + b.1) * d);
            inner[k] = corner((at[k].0 - dx, at[k].1 - dy), uv[k], c, z[k]);
            outer[k] = corner((at[k].0 + dx, at[k].1 + dy), uv[k], Rgba([c.0[0], c.0[1], c.0[2], 0]), z[k]);
        }
        if c.0[3] == 0 || self.outside(&outer) {
            return;
        }
        self.put(tex, Blend::Alpha, &inner);
        for i in 0..4 {
            let (a, b) = (ROUND[i], ROUND[(i + 1) & 3]);
            self.put(tex, Blend::Alpha, &[outer[a], outer[b], inner[a], inner[b]]);
        }
    }
    /// Blending for what follows (until changed): `Alpha` at the start. `quad` has its own.
    pub fn blend(&mut self, b: Blend) {
        self.blend = b;
    }
    pub fn camera(&mut self, c: Camera) {
        if self.cmds.try_reserve(1).is_ok() && self.cameras.try_reserve(1).is_ok() {
            self.cmds.push(Cmd::Camera(self.cameras.len() as u16));
            self.cameras.push(c);
        }
    }
    pub fn look(&mut self, l: &crate::Look) {
        if self.looks.last() != Some(l) && self.looks.try_reserve(1).is_ok() {
            self.looks.push(*l);
        }
    }
    /// With the camera and look set last. Without a camera nothing is drawn. All opaque parts first, then the glass from
    /// back to front.
    pub fn mesh(&mut self, mesh: Tex, part: u8, tex: Tex, at: &Mat, tint: Rgba) {
        if self.cameras.is_empty() || tint.0[3] == 0 || self.seen == NOTHING {
            return;
        }
        if self.mats.try_reserve(1).is_err() || self.cmds.try_reserve(2).is_err() {
            return;
        }
        if self.looks.is_empty() {
            self.looks.push(crate::Look::default());
        }
        if self.mats.last() != Some(at) {
            self.mats.push(*at);
        }
        self.hand_over_clip();
        let (look, at) = ((self.looks.len() - 1) as u16, (self.mats.len() - 1) as u16);
        self.cmds.push(Cmd::Mesh { mesh, part, tex, look, at, tint: tint.0 });
    }
}

/// For `List::band`; `uv` in points of the texture
pub fn corner(at: (f32, f32), uv: (f32, f32), c: Rgba, z: f32) -> Vtx {
    let f = |v| fix(v) as i16;
    Vtx { x: f(at.0), y: f(at.1), z: f(z), pad: 0, u: 0, v: 0, rgba: c.0 }.on(uv)
}
impl Vtx {
    /// The same corner at another place of the texture
    pub fn on(self, (u, v): (f32, f32)) -> Vtx {
        Vtx { u: fix(u) as i16, v: fix(v) as i16, ..self }
    }
}
/// The corners of a sprite that is turned round its middle, in the order `quad` and `card` want them
pub fn corners(s: &Sprite, x: f32, y: f32, angle: f32, scale: f32) -> [(f32, f32); 4] {
    let (sin, cos) = crate::mat::sin_cos(angle);
    let k = if s.scale > 1 { scale * 0.5 / s.scale as f32 } else { scale * 0.5 };
    let (w, h) = (s.w as f32 * k, s.h as f32 * k);
    let (a, b, c, d) = (w * cos, w * sin, h * sin, h * cos);
    [(x - a + c, y - b - d), (x + a + c, y + b - d), (x - a - c, y - b + d), (x + a - c, y + b + d)]
}
/// The place of a sprite in its texture, in the same order
pub fn texels(s: &Sprite) -> [(f32, f32); 4] {
    let (l, t, r, b) = (s.x as f32, s.y as f32, s.x as f32 + s.w as f32, s.y as f32 + s.h as f32);
    [(l, t), (r, t), (l, b), (r, b)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    const T: Tex = Tex::asset(0, 0);
    const S: Sprite = Sprite { tex: T, x: 10, y: 20, w: 12, h: 8, scale: 1 };
    fn list() -> List {
        let mut l = List::default();
        l.clear(Rgba::BLACK);
        l
    }
    /// From, to on the screen and in the texture for every upright rectangle: x, then y, in points
    fn boxes(l: &List) -> Vec<[[f32; 4]; 2]> {
        let q = |a: i16| a as f32 / 16.0;
        let b =
            |v: &[Vtx]| [[q(v[0].x), q(v[5].x), q(v[0].u), q(v[5].u)], [q(v[0].y), q(v[5].y), q(v[0].v), q(v[5].v)]];
        l.verts.chunks(6).map(b).collect()
    }

    #[test]
    fn neighbours_become_one_order() {
        let mut l = list();
        l.sprite(&S, 0., 0., Rgba::WHITE, 0.);
        l.sprite(&S, 20., 0., Rgba::BLACK, 0.);
        l.rect(Rect::new(0., 0., 9., 9.), Rgba::WHITE, 0.);
        l.blend(Blend::Add);
        l.rect(Rect::new(0., 0., 9., 9.), Rgba::WHITE, 0.);
        let tris = |tex, blend, first, count| Cmd::Tris { tex, blend, first, count };
        let want =
            [tris(T, Blend::Alpha, 0, 12), tris(Tex::NONE, Blend::Alpha, 12, 6), tris(Tex::NONE, Blend::Add, 18, 6)];
        assert_eq!(l.cmds, want);
    }
    #[test]
    fn a_clip_is_only_told_when_something_is_drawn_in_it() {
        let mut l = list();
        let c = Rgba::WHITE;
        l.clip(Some(Rect::new(1., 1., 5., 5.)));
        l.clip(Some(Rect::new(10.4, 10.6, 20., 20.)));
        l.sprite(&S, 12., 12., c, 0.);
        // back to the same clip: nothing to tell, and the order goes on
        l.clip(None);
        l.clip(Some(Rect::new(10.4, 10.6, 20., 20.)));
        l.sprite(&S, 12., 14., c, 0.);
        // nothing of these is seen
        l.sprite(&S, 30., 12., c, 0.);
        l.rect(Rect::new(0., 0., 400., 11.), c, 0.);
        l.nine(&Nine { sprite: S, edge: [2; 4], repeat: false }, Rect::new(31., 0., 50., 240.), c, 0.);
        l.clip(Some(Rect::new(50., 50., 0., 9.)));
        l.rect(Rect::new(0., 0., 400., 240.), c, 0.);
        assert_eq!(l.cmds.len(), 2);
        assert_eq!(l.cmds[0], Cmd::Clip(Some(Rect::new(10., 11., 20., 20.))));
        assert_eq!(l.verts.len(), 12);
        l.clip(None);
        l.rect(Rect::new(0., 0., 400., 240.), c, 0.);
        assert_eq!(l.cmds[2], Cmd::Clip(None));
    }
    #[test]
    fn what_one_eye_sees_is_kept() {
        let mut l = list();
        l.sprite(&S, 401., 0., Rgba::WHITE, 0.);
        assert!(l.verts.is_empty());
        l.sprite(&S, 401., 0., Rgba::WHITE, 4.);
        l.sprite(&S, -13., 0., Rgba::WHITE, -4.);
        assert_eq!(l.verts.len(), 12);
        l.sprite(&S, 402., 0., Rgba::WHITE, 4.);
        l.quad(T, Blend::Alpha, corners(&S, -20., 50., 0.5, 1.), texels(&S), [Rgba::WHITE; 4], [4.; 4]);
        assert_eq!(l.verts.len(), 12);
    }
    #[test]
    fn a_sign_shows_to_the_other_side_in_a_field_that_is_turned_round() {
        let mut l = list();
        l.sign(&S, 40., 50., Rgba::WHITE, 0.);
        l.sprite(&S, 40., 50., Rgba::WHITE, 0.);
        l.turn(Some(320.));
        l.sign(&S, 40., 50., Rgba::WHITE, 0.);
        l.sprite(&S, 40., 50., Rgba::WHITE, 0.);
        let b = boxes(&l);
        assert_eq!(b[0], b[1]);
        let ([x0, x1, t0, t1], [y0, y1, v0, v1]) = (b[1][0], b[1][1]);
        assert_eq!(b[3], [[320. - x1, 320. - x0, t0, t1], [y0, y1, v0, v1]]);
        assert_eq!(b[2], [[320. - x1, 320. - x0, t1, t0], [y0, y1, v0, v1]]);
    }
    #[test]
    fn nothing_to_see_nothing_drawn() {
        let mut l = list();
        l.rect(Rect::new(0., 0., 9., 9.), Rgba::CLEAR, 0.);
        l.rect(Rect::new(0., 0., -9., 9.), Rgba::WHITE, 0.);
        l.rect(Rect::new(f32::NAN, 0., f32::INFINITY, 9.), Rgba::WHITE, 0.);
        l.nine(&Nine { sprite: S, edge: [2; 4], repeat: true }, Rect::new(0., 0., -5., 9.), Rgba::WHITE, 0.);
        l.turned(&S, 1e30, 0., 0., 1., Rgba::WHITE, 0.);
        l.mesh(T, 0, Tex::NONE, &Mat::ONE, Rgba::WHITE);
        assert!(l.cmds.is_empty(), "{:?}", l.cmds);
    }
    #[test]
    fn a_nine_that_stretches() {
        let mut l = list();
        let n = Nine { sprite: S, edge: [3, 2, 4, 1], repeat: false };
        l.nine(&n, Rect::new(100., 50., 40., 8.), Rgba::WHITE, 0.);
        let b = boxes(&l);
        assert_eq!(b.len(), 9);
        assert_eq!(b[0], [[100., 103., 10., 13.], [50., 52., 20., 22.]]);
        // wider than in the picture: from the middle of the first point to that of the last. As high as there: as it is.
        assert_eq!(b[4], [[103., 136., 13.5, 17.5], [52., 57., 22., 27.]]);
        assert_eq!(b[8], [[136., 140., 18., 22.], [57., 58., 27., 28.]]);
    }
    #[test]
    fn a_nine_that_repeats() {
        let mut l = list();
        let n = Nine { sprite: Sprite { w: 24, h: 16, scale: 2, ..S }, edge: [3, 2, 4, 1], repeat: true };
        l.nine(&n, Rect::new(100., 50., 20., 8.), Rgba::WHITE, 0.);
        let b = boxes(&l);
        // 12 x 8 points on the screen: the middle is 5 wide and needs 13
        assert_eq!(b.len(), 3 * 5);
        let row: Vec<_> = b[..5].iter().map(|b| b[0]).collect();
        let want = [
            [100., 103., 10., 16.],
            [103., 108., 16., 26.],
            [108., 113., 16., 26.],
            [113., 116., 16., 22.],
            [116., 120., 26., 34.],
        ];
        assert_eq!(row, want);
    }
    #[test]
    fn a_nine_smaller_than_its_corners() {
        let mut l = list();
        let n = Nine { sprite: S, edge: [4, 4, 4, 4], repeat: false };
        l.nine(&n, Rect::new(10., 10., 30., 4.), Rgba::WHITE, 0.);
        let b = boxes(&l);
        // half as large in both directions, so they stay round
        assert_eq!((b.len(), b[0]), (6, [[10., 12., 10., 14.], [10., 12., 20., 24.]]));
        assert_eq!(b[5], [[38., 40., 18., 22.], [12., 14., 24., 28.]]);
    }
    #[test]
    fn a_card_upright_is_exact_inside() {
        let mut l = list();
        l.card(T, corners(&S, 26., 24., 0.0, 1.0), texels(&S), Rgba::WHITE, [0.; 4]);
        assert_eq!((l.cmds.len(), l.verts.len()), (1, 30));
        assert_eq!(boxes(&l)[0], [[20.5, 31.5, 10., 22.], [20.5, 27.5, 20., 28.]]);
        // the same for a card seen from behind
        l.clear(Rgba::BLACK);
        let [a, b, c, d] = corners(&S, 26., 24., 0.0, 1.0);
        l.card(T, [b, a, d, c], texels(&S), Rgba::WHITE, [0.; 4]);
        assert_eq!(boxes(&l)[0][0], [31.5, 20.5, 10., 22.]);
    }
    #[test]
    fn a_page_over_another() {
        let (mut a, mut b) = (list(), list());
        let look = crate::Look { shine: 0.0, ..crate::Look::PAINTED };
        let camera = Camera { view: Mat::ONE, fov: 1., near: 1., far: 9., glass: 5., eyes: 0. };
        for l in [&mut a, &mut b] {
            l.clip(Some(Rect::new(0., 0., 50., 50.)));
            l.blend(Blend::Solid);
            l.sprite(&S, 0., 0., Rgba::WHITE, 0.);
            l.camera(camera);
            l.look(&look);
            l.mesh(T, 0, T, &Mat::ONE, Rgba::WHITE);
        }
        a.lay(&b, 0.5);
        let half = [255, 255, 255, 127];
        assert_eq!((a.verts[5].rgba, a.verts[6].rgba), ([255; 4], half));
        let clip = Cmd::Clip(Some(Rect::new(0., 0., 50., 50.)));
        let want = [
            Cmd::Clip(None),
            clip,
            Cmd::Tris { tex: T, blend: Blend::Alpha, first: 6, count: 6 },
            Cmd::Camera(1),
            Cmd::Mesh { mesh: T, part: 0, tex: T, look: 1, at: 1, tint: half },
            Cmd::Clip(None),
        ];
        assert_eq!(a.cmds[4..], want);
        // what comes after it is told where it may be drawn
        a.clip(Some(Rect::new(0., 0., 50., 50.)));
        a.sprite(&S, 0., 0., Rgba::WHITE, 0.);
        assert_eq!(a.cmds[10], clip);
    }
    /// What is drawn upright lies on the screen as one sees it who holds the console on its side.
    #[test]
    fn upright() {
        for (right, corner, clip) in [(true, (0, 239), (20.0, 200.0)), (false, (399, 0), (350.0, 10.0))] {
            let mut up = List::default();
            up.upright();
            up.rect(Rect::new(0.0, 0.0, 1.0, 1.0), Rgba::WHITE, 5.0);
            up.clip(Some(Rect::new(10.0, 20.0, 30.0, 30.0)));
            up.rect(Rect::new(0.0, 390.0, 240.0, 10.0), Rgba::WHITE, 0.0);
            up.rect(Rect::new(0.0, 0.0, 240.0, 400.0), Rgba::WHITE, 0.0);
            assert_eq!(up.verts.len(), 12, "what lies outside the clip is not drawn");
            let mut l = List::default();
            l.lay_upright(&up, right, 400.0);
            let least = |f: fn(&Vtx) -> i16| l.verts[..6].iter().map(f).min().unwrap() / 16;
            assert_eq!((least(|v| v.x), least(|v| v.y)), corner);
            let clips = l.cmds.iter().filter_map(|c| if let Cmd::Clip(Some(r)) = c { Some((r.x, r.y)) } else { None });
            assert_eq!(clips.collect::<Vec<_>>(), [clip]);
        }
    }
    /// A second frame like the first asks for no memory.
    #[test]
    fn memory_is_kept() {
        let mut l = list();
        let mut size = vec![];
        for _ in 0..3 {
            l.clear(Rgba::BLACK);
            for i in 0..300 {
                l.clip(Some(Rect::new(0., 0., 300. - i as f32, 200.)));
                l.sprite(&S, i as f32, 5., Rgba::WHITE, 0.);
            }
            size.push((l.verts.capacity(), l.cmds.capacity()));
        }
        assert_eq!(size[0], size[2]);
        assert_eq!(core::mem::size_of::<Vtx>(), 16);
    }
    #[test]
    fn a_fan_is_one_shape_and_goes_on_with_the_last_order() {
        let mut l = List::default();
        l.clear(Rgba::BLACK);
        let at = |x: f32, y: f32| corner((x, y), (0.0, 0.0), Rgba::WHITE, 0.0);
        let five = [at(10.0, 10.0), at(30.0, 10.0), at(40.0, 20.0), at(30.0, 30.0), at(10.0, 30.0)];
        let (cmds, verts) = (l.cmds.len(), l.verts.len());
        l.fan(Tex::COVER, Blend::Alpha, &five);
        l.fan(Tex::COVER, Blend::Alpha, &five[..3]);
        assert_eq!((l.cmds.len() - cmds, l.verts.len() - verts), (1, 12));
        // nothing of these: too few corners, beside the screen, not to be seen
        l.fan(Tex::COVER, Blend::Alpha, &five[..2]);
        l.fan(Tex::COVER, Blend::Alpha, &five.map(|v| Vtx { x: v.x - 6000, ..v }));
        l.fan(Tex::COVER, Blend::Alpha, &five.map(|v| Vtx { rgba: [255, 255, 255, 0], ..v }));
        l.fan(Tex::COVER, Blend::Alpha, &[]);
        assert_eq!(l.verts.len() - verts, 12);
    }
}
