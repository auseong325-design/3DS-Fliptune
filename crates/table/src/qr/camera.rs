// SPDX-License-Identifier: GPL-3.0-only
//! The camera gives away one picture. Another exposure is requested only after the worker returns.
use crate::work::{self, Asked};
use alloc::{string::String, vec::Vec};
use ft_base::{room, Error, Res};
use ft_image::{Fit, Loader, Picture};
use ft_qr::{Read, Reader};
use ft_view::{model::Shot, Intent};

pub(super) enum From {
    Camera(Shot),
    Card(String),
}
/// The PC link and the receipt printer use the same incremental camera worker.
pub(crate) fn scan_screen(shot: Shot, out: &mut Vec<Intent>) -> Asked<Res<Read>> {
    start(From::Camera(shot), out, true)
}
pub(super) fn scan(source: From, out: &mut Vec<Intent>) -> Asked<Res<Read>> {
    start(source, out, false)
}
fn start(source: From, out: &mut Vec<Intent>, screen: bool) -> Asked<Res<Read>> {
    let mut reader: Option<Reader> = None;
    let mut loader: Option<Loader> = None;
    let mut image: Option<Picture> = None;
    let mut input = Some(source);
    let mut grey = Vec::new();
    let mut pos = 0;
    work::steps(out, move |card| {
        let read = if screen { Reader::screen } else { Reader::new };
        if let Some(r) = &mut reader {
            return r.step();
        }
        if let Some(l) = &mut loader {
            for _ in 0..3 {
                if l.step()? {
                    image = Some(loader.take().ok_or(Error::Missing)?.take()?);
                    break;
                }
            }
        } else if let Some(p) = &mut image {
            let w = p.w as usize;
            let h = p.h as usize;
            if grey.is_empty() {
                grey = room::zeros(w * h)?
            }
            let end = (pos + 4096).min(w * h);
            let pixels = p.rgb.get_mut(3 * pos..3 * end).ok_or(Error::Bad("photo"))?;
            for (rgb, b) in pixels.as_chunks_mut::<3>().0.iter_mut().zip(&mut grey[pos..end]) {
                *b = (rgb[0].midpoint(rgb[2])).midpoint(rgb[1]);
                rgb.fill(0)
            }
            pos = end;
            if end == w * h {
                image = None;
                reader = Some(Reader::new(core::mem::take(&mut grey), w, h)?)
            }
        } else if let Some(src) = input.take() {
            match src {
                From::Card(path) => {
                    loader = Some(Loader::open(card.open(&path)?, Fit { w: 800, h: 800, fill: false }, 3 << 20)?)
                }
                From::Camera(Shot::Grey(v)) => reader = Some(read(v, 400, 240)?),
                From::Camera(Shot::Picture { w, h, mut left, .. }) => {
                    let size = w as usize * h as usize;
                    if size != left.len() || size > 640 * 480 {
                        return Err(Error::Bad("photo"));
                    }
                    if pos == 0 {
                        grey = room::zeros(size)?
                    }
                    let end = (pos + 4096).min(size);
                    for (rgb, b) in left[pos..end].iter_mut().zip(&mut grey[pos..end]) {
                        *b =
                            ((*rgb >> 8) as u8 & 248).midpoint(((*rgb as u8) << 3).midpoint(((*rgb >> 3) as u8) & 252));
                        *rgb = 0
                    }
                    pos = end;
                    if end == size {
                        reader = Some(read(core::mem::take(&mut grey), w as usize, h as usize)?)
                    } else {
                        input = Some(From::Camera(Shot::Picture { w, h, left, right: None }))
                    }
                }
                _ => return Err(Error::Missing),
            }
        } else {
            return Err(Error::Missing);
        }
        Ok(None)
    })
}
