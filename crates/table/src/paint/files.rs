// SPDX-License-Identifier: GPL-3.0-only
//! Drawings on their way to the card and back, and photographs that lie under one. All of it on the worker's side.
use super::canvas::{paper_at, Canvas, PAINT};
use crate::work::{self, Asked, Body};
use alloc::{boxed::Box, string::String, vec::Vec};
use ft_base::{files, room, sync::Try, Error, Res, Source};
use ft_drawer::{
    page::{self, Page},
    store::Note,
};
use ft_image::{Fit, Loader};
use ft_view::Intent;

/// Larger files are no drawings of either edition.
const MOST: usize = 1536 << 10;
const PIECE: usize = 32 << 10;
/// Memory for reading a photograph
const PHOTO: usize = 2 << 20;

/// A drawing as it is written: the same file as in the DSi edition, a PNG with the layers and the trail in it
pub struct Drawing(Try<Page>);
impl Drawing {
    /// A copy of what lies on the sheet. How it looks with its paper is left to the worker.
    pub fn of(c: &Canvas, depth: u8) -> Res<Drawing> {
        let mut layers = Vec::new();
        layers.try_reserve_exact(2 * c.w * c.h).map_err(|_| Error::NoMemory)?;
        layers.extend_from_slice(c.layer(0));
        layers.extend_from_slice(c.layer(1));
        let trail = room::copy(c.trail(super::trail::FILE))?;
        let (w, h, active, paper) = (c.w, c.h, c.active, c.paper());
        let page = Page { w, h, layers, active, paper, mark: 0x10 | depth, trail, ..Page::default() };
        Ok(Drawing(Try::new(page)))
    }
}
impl Body for Drawing {
    fn write(&self, put: &mut dyn FnMut(&[u8]) -> Res<()>) -> Res<()> {
        // nobody else has it: the page has given it away
        let mut p = self.0.get().ok_or(Error::Missing)?;
        let p = &mut *p;
        if p.flat.is_empty() {
            let (below, above) = p.layers.split_at(p.w * p.h);
            let mut flat = room::copy(above)?;
            for (i, (v, b)) in flat.iter_mut().zip(below).enumerate().filter(|(_, (v, _))| **v & PAINT == 0) {
                *v = if b & PAINT != 0 { *b } else { paper_at(p.paper, i % p.w, i / p.w) | PAINT };
            }
            p.flat = flat;
        }
        p.write(put)
    }
}
/// What was opened: the sheet, where it lies if it is a thing of the drawer, how deep it was shown
pub struct Opened {
    pub canvas: Canvas,
    pub note: Option<Note>,
    pub depth: Option<u8>,
}
fn sheet_of(p: Page) -> Res<Canvas> {
    if p.w > super::canvas::MOST.0 || p.h > super::canvas::MOST.1 {
        return Err(Error::TooBig);
    }
    let n = p.w * p.h;
    match p.layers.len() / n {
        2 => Canvas::of(p.w, p.h, &p.layers, p.paper, p.active, p.trail),
        1 => Canvas::of(p.w, p.h, &p.layers, p.paper, 1, Vec::new()),
        _ => Canvas::of(p.w, p.h, &p.flat, 0, 1, Vec::new()),
    }
}
/// An empty sheet. Half a megabyte has to be cleared for one: too long for a picture of the screen.
pub fn clear(out: &mut Vec<Intent>, (w, h): (usize, usize), paper: u8) -> Asked<Res<Canvas>> {
    work::steps(out, move |_| Canvas::new(w, h, paper).map(Some))
}
/// The same where a drawing is waited for
pub fn blank(out: &mut Vec<Intent>, (w, h): (usize, usize), paper: u8) -> Asked<Res<Opened>> {
    work::steps(out, move |_| Ok(Some(Opened { canvas: Canvas::new(w, h, paper)?, note: None, depth: None })))
}
/// A drawing of the drawer, or any other picture as one: then it lies on the layer behind.
pub fn open(out: &mut Vec<Intent>, path: String) -> Asked<Res<Opened>> {
    let mut from: Option<Box<dyn Source>> = None;
    let mut data = Vec::new();
    let mut loader = None;
    let mut at = 0;
    work::steps(out, move |card| {
        if loader.is_some() {
            let Some((w, h, px)) = read_photo(&mut loader)? else { return Ok(None) };
            let mut canvas = Canvas::new(w, h, 0)?;
            canvas.active = 0;
            canvas.begin();
            canvas.paste(&px, w, 0, 0, 1);
            canvas.end();
            canvas.active = 1;
            return Ok(Some(Opened { canvas, note: None, depth: None }));
        }
        let f = match &mut from {
            Some(f) => f,
            none => none.insert(card.open(&path)?),
        };
        let long = usize::try_from(f.len()).unwrap_or(usize::MAX);
        if files::ext(&path).eq_ignore_ascii_case("png") && long <= MOST {
            if data.is_empty() {
                data = room::zeros(long)?;
            }
            let end = long.min(at + PIECE);
            f.read_full(at as u64, &mut data[at..end])?;
            at = end;
            if at < long {
                return Ok(None);
            }
            if let Ok(p) = page::read(&core::mem::take(&mut data)) {
                let depth = (p.mark & 0x10 != 0).then_some(p.mark & 7);
                if let Ok(canvas) = sheet_of(p) {
                    return Ok(Some(Opened { canvas, note: crate::made::note_at(card, &path)?, depth }));
                }
            }
        }
        loader = Some(Loader::open(card.open(&path)?, Fit { w: 320, h: 240, fill: false }, PHOTO)?);
        Ok(None)
    })
}
pub type Dots = (usize, usize, Vec<u16>);
/// A picture as points of a sheet, at most `w` x `h`. For the cover of a square sheet it leaves nothing of it free: its longer
/// side stands over, and the hand shifts it.
pub fn photo(out: &mut Vec<Intent>, path: String, (w, h): (usize, usize), cover: bool) -> Asked<Res<Dots>> {
    let mut loader = None;
    work::steps(out, move |card| {
        if loader.is_none() {
            let mut src = card.open(&path)?;
            let mut fit = Fit { w: w as u16, h: h as u16, fill: false };
            if cover && w == h {
                let (_, a, b) = ft_image::look(&mut *src)?;
                let long = (w as u32 * a.max(b)).div_ceil(a.min(b)).min(2 * w as u32) as u16;
                (fit.w, fit.h) = (long, long);
            }
            loader = Some(Loader::open(src, fit, PHOTO)?);
        }
        read_photo(&mut loader)
    })
}
/// A picture for a place of exactly `w` x `h` that it covers: as fine as the place is, also when it stands and the place lies.
pub fn filling(out: &mut Vec<Intent>, path: String, (w, h): (usize, usize)) -> Asked<Res<Dots>> {
    let mut loader = None;
    work::steps(out, move |card| {
        if loader.is_none() {
            let open = |w, h| Loader::open(card.open(&path)?, Fit { w: w as u16, h: h as u16, fill: true }, PHOTO);
            let first = open(w, h)?;
            // the camera was held upright: the place lies on its side in the file
            loader = Some(if first.turn() > 4 {
                drop(first);
                open(h, w)?
            } else {
                first
            });
        }
        read_photo(&mut loader)
    })
}
fn read_photo(loader: &mut Option<Loader>) -> Res<Option<Dots>> {
    // one step of the loader is much shorter than a step of the worker
    for _ in 0..8 {
        let Some(l) = loader else { return Err(Error::Missing) };
        if l.step()? {
            let Some(done) = loader.take() else { return Err(Error::Missing) };
            let turn = done.turn();
            let p = done.take()?.turned(turn)?;
            let (w, h) = (p.w as usize, p.h as usize);
            let mut px = Vec::new();
            px.try_reserve_exact(w * h).map_err(|_| Error::NoMemory)?;
            // the fine pattern hides the steps between 32 shades
            const FINE: [u8; 16] = [0, 4, 1, 5, 6, 2, 7, 3, 1, 5, 0, 4, 7, 3, 6, 2];
            px.extend(p.rgb.as_chunks::<3>().0.iter().enumerate().map(|(i, c)| {
                let d = FINE[((i / w) & 3) * 4 + ((i % w) & 3)];
                let v = |c: u8| (c.saturating_add(d) >> 3) as u16;
                PAINT | v(c[2]) << 10 | v(c[1]) << 5 | v(c[0])
            }));
            return Ok(Some((w, h, px)));
        }
    }
    Ok(None)
}
