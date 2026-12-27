// SPDX-License-Identifier: GPL-3.0-only
//! A step: everything the renderer gets for one frame, as a file. A PC writes steps, `console.c` plays them on the console and
//! saves what its screens show, and the PC compares that with `ft-soft`. Any list can become a step, so whole screens of the
//! player can be checked without the player.
#![cfg_attr(target_os = "horizon", no_std)]
extern crate alloc;
use alloc::{sync::Arc, vec::Vec};
use ft_base::{Error, Rd, Res, Wr};
use ft_draw::{Blend, Camera, Cmd, Fill, List, Look, Mat, Rect, Rgba, Tex, Upload, Vtx};

#[cfg(target_os = "horizon")]
mod console;
#[cfg(target_os = "horizon")]
#[path = "../../chip/src/eye.rs"]
#[allow(dead_code)]
mod eye;
#[cfg(target_os = "horizon")]
#[path = "../../chip/src/film.rs"]
#[allow(dead_code)]
mod film;

#[derive(Default)]
pub struct Step {
    /// Number and file of each group that comes in, and the numbers of those that go
    pub groups: Vec<(u16, Vec<u8>)>,
    pub gone: Vec<u16>,
    pub uploads: Vec<Upload>,
    pub depth: f32,
    pub top: List,
    pub low: List,
}
impl Step {
    pub fn write(&self) -> Vec<u8> {
        let mut w = Wr::new();
        w.u32(self.groups.len() as u32);
        for (n, d) in &self.groups {
            w.u16(*n).u32(d.len() as u32).bytes(d);
        }
        w.u32(self.gone.len() as u32);
        for n in &self.gone {
            w.u16(*n);
        }
        w.u32(self.uploads.len() as u32);
        for u in &self.uploads {
            w.u16(u.tex.0);
            match &u.what {
                Fill::Letters { x, y, w: wide, h, rows } => {
                    w.u8(0).u16(*x).u16(*y).u16(*wide).u16(*h).u32(rows.len() as u32).bytes(rows)
                }
                Fill::Tiles(d) => w.u8(1).u32(d.len() as u32).bytes(d),
                Fill::Make { w: wide, h, clear, smooth } => {
                    w.u8(2).u16(*wide).u16(*h).u8(*clear as u8).u8(*smooth as u8)
                }
                Fill::Part { x, y, w: wide, h, tiles } => {
                    w.u8(3).u16(*x).u16(*y).u16(*wide).u16(*h).u32(tiles.len() as u32).bytes(tiles)
                }
                Fill::Drop => w.u8(4),
            };
        }
        floats(&mut w, &[self.depth]);
        write_list(&mut w, &self.top);
        write_list(&mut w, &self.low);
        w.data
    }
    pub fn read(d: &[u8]) -> Res<Step> {
        let r = &mut Rd::new(d);
        Ok(Step {
            groups: many(r, |r| Ok((r.u16le()?, block(r)?)))?,
            gone: many(r, |r| r.u16le())?,
            uploads: many(r, |r| {
                let tex = Tex(r.u16le()?);
                let what = match r.u8()? {
                    0 => {
                        let [x, y, w, h] = [r.u16le()?, r.u16le()?, r.u16le()?, r.u16le()?];
                        Fill::Letters { x, y, w, h, rows: block(r)? }
                    }
                    1 => Fill::Tiles(Arc::new(block(r)?)),
                    2 => Fill::Make { w: r.u16le()?, h: r.u16le()?, clear: r.u8()? != 0, smooth: r.u8()? != 0 },
                    3 => {
                        let [x, y, w, h] = [r.u16le()?, r.u16le()?, r.u16le()?, r.u16le()?];
                        Fill::Part { x, y, w, h, tiles: block(r)? }
                    }
                    _ => Fill::Drop,
                };
                Ok(Upload { tex, what })
            })?,
            depth: float(r)?,
            top: read_list(r)?,
            low: read_list(r)?,
        })
    }
}
fn floats(w: &mut Wr, v: &[f32]) {
    for v in v {
        w.u32(v.to_bits());
    }
}
fn float(r: &mut Rd) -> Res<f32> {
    Ok(f32::from_bits(r.u32le()?))
}
fn row<const N: usize>(r: &mut Rd) -> Res<[f32; N]> {
    let mut v = [0.0; N];
    for v in &mut v {
        *v = float(r)?;
    }
    Ok(v)
}
fn block(r: &mut Rd) -> Res<Vec<u8>> {
    let n = r.u32le()? as usize;
    Ok(r.take(n)?.to_vec())
}
fn many<T>(r: &mut Rd, f: impl Fn(&mut Rd) -> Res<T>) -> Res<Vec<T>> {
    let n = r.u32le()?;
    (0..n).map(|_| f(r)).collect()
}
fn write_mat(w: &mut Wr, m: &Mat) {
    m.0.iter().for_each(|m| floats(w, m))
}
fn read_mat(r: &mut Rd) -> Res<Mat> {
    Ok(Mat([row(r)?, row(r)?, row(r)?]))
}
fn write_list(w: &mut Wr, l: &List) {
    w.bytes(&l.ground.0).u32(l.verts.len() as u32);
    for v in &l.verts {
        w.i16(v.x).i16(v.y).i16(v.z).i16(v.u).i16(v.v).bytes(&v.rgba);
    }
    w.u32(l.cmds.len() as u32);
    for c in &l.cmds {
        match *c {
            Cmd::Tris { tex, blend, first, count } => w.u8(blend as u8).u16(tex.0).u32(first).u32(count),
            Cmd::Clip(None) => w.u8(4),
            Cmd::Clip(Some(r)) => w.u8(5).u16(r.x as u16).u16(r.y as u16).u16(r.w as u16).u16(r.h as u16),
            Cmd::Camera(i) => w.u8(6).u16(i),
            Cmd::Mesh { mesh, part, tex, look, at, tint } => {
                w.u8(7).u16(mesh.0).u8(part).u16(tex.0).u16(look).u16(at).bytes(&tint)
            }
        };
    }
    w.u32(l.cameras.len() as u32);
    for c in &l.cameras {
        write_mat(w, &c.view);
        floats(w, &[c.fov, c.near, c.far, c.glass, c.eyes]);
    }
    w.u32(l.looks.len() as u32);
    for k in &l.looks {
        [k.around, k.key, k.key_rgb, k.fill, k.fill_rgb].iter().for_each(|v| floats(w, v));
        floats(w, &[k.shine, k.power, k.mirror, k.facing]);
        w.u16(k.room.0);
    }
    w.u32(l.mats.len() as u32);
    l.mats.iter().for_each(|m| write_mat(w, m));
}
fn read_list(r: &mut Rd) -> Res<List> {
    let mut l = List::default();
    l.clear(Rgba(r.array()?));
    l.verts = many(r, |r| {
        let [x, y, z, u, v] = [r.i16le()?, r.i16le()?, r.i16le()?, r.i16le()?, r.i16le()?];
        Ok(Vtx { x, y, z, pad: 0, u, v, rgba: r.array()? })
    })?;
    l.cmds = many(r, |r| {
        Ok(match r.u8()? {
            4 => Cmd::Clip(None),
            5 => {
                let [x, y, w, h] = [r.u16le()?, r.u16le()?, r.u16le()?, r.u16le()?].map(|v| v as f32);
                Cmd::Clip(Some(Rect { x, y, w, h }))
            }
            6 => Cmd::Camera(r.u16le()?),
            7 => {
                let (mesh, part, tex) = (Tex(r.u16le()?), r.u8()?, Tex(r.u16le()?));
                Cmd::Mesh { mesh, part, tex, look: r.u16le()?, at: r.u16le()?, tint: r.array()? }
            }
            b => {
                let all = [Blend::Solid, Blend::Alpha, Blend::Add, Blend::Multiply];
                let blend = *all.get(b as usize).ok_or(Error::Bad("order"))?;
                Cmd::Tris { tex: Tex(r.u16le()?), blend, first: r.u32le()?, count: r.u32le()? }
            }
        })
    })?;
    l.cameras = many(r, |r| {
        let (view, [fov, near, far, glass, eyes]) = (read_mat(r)?, row(r)?);
        Ok(Camera { view, fov, near, far, glass, eyes })
    })?;
    l.looks = many(r, |r| {
        let [around, key, key_rgb, fill, fill_rgb] = [row(r)?, row(r)?, row(r)?, row(r)?, row(r)?];
        let [shine, power, mirror, facing] = row(r)?;
        Ok(Look { around, key, key_rgb, fill, fill_rgb, shine, power, mirror, facing, room: Tex(r.u16le()?) })
    })?;
    l.mats = many(r, read_mat)?;
    Ok(l)
}
