// SPDX-License-Identifier: GPL-3.0-only
//! The open book on the desk: paper on both screens, the page that goes over, the folded corner
use super::{
    held::{Held, Hold},
    lay::{broad, Plate, Set},
    notes::Notes,
    pics::{fit, Pics},
    print::{no_picture, why, Links, Printed, Printer},
};
use crate::{
    art::reader as art,
    kit::{self, Pen, Side, Stock},
};
use alloc::format;
use ft_draw::{Align, Blend, Font, List, Rect, Rgba, Tex};

/// The part of the paper that a list shows
#[derive(Clone, Copy)]
struct View {
    hold: Hold,
    /// From the paper to the list
    dx: f32,
    dy: f32,
    column: usize,
}
/// How the open book is looked at
pub struct Look<'a> {
    pub hold: Hold,
    pub set: Set,
    pub batang: bool,
    pub pics: &'a Pics,
    pub notes: &'a Notes,
    /// How far the page is still below its place, while the book is opened or put back
    pub down: f32,
    /// 0 to 1, which picture of the page is enlarged, and where it lies then
    pub zoom: (f32, usize, Rect),
    /// Something lies on the lower half: nothing is printed there.
    pub bare: bool,
    /// How much of the circle round the found word is drawn
    pub circle: f32,
}
const FAR: f32 = 100.0;
/// Edges of the pages before and after the open one
const EDGE: f32 = 8.0;

pub fn stock(h: &Held) -> Stock {
    [Stock::White, Stock::Cream, Stock::Black][h.state.paper.min(2) as usize]
}
/// Darkness between two places, from left to right
fn across(l: &mut List, r: Rect, a: Rgba, b: Rgba) {
    let at = [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)];
    l.quad(Tex::NONE, Blend::Alpha, at, [(0.0, 0.0); 4], [a, b, a, b], [0.0; 4]);
}
const DARK: Rgba = Rgba([20, 14, 6, 255]);

/// What is printed on this screen, by the view of it: an upright book is drawn as it is held.
fn on_screen(p: &mut Pen, side: Side, look: &Look, draw: impl FnOnce(&mut Pen, View)) {
    let top = side == Side::Top;
    if look.hold == Hold::Flat {
        let (dx, dy) = if top { (40.0, 0.0) } else { (0.0, -240.0) };
        return draw(p, View { hold: look.hold, dx, dy: dy + look.down, column: !top as usize });
    }
    let left = (look.hold == Hold::Left) == top;
    let v = View {
        hold: look.hold,
        dx: if left { 0.0 } else { -240.0 },
        dy: if top { 40.0 } else { 0.0 } + look.down,
        column: !left as usize,
    };
    let mut l = List::default();
    l.upright();
    draw(&mut Pen::new(p.m, &mut l, p.t), v);
    p.l.lay_upright(&l, look.hold == Hold::Right, if top { 400.0 } else { 320.0 });
}
/// A sticky note that is unfolded lies over everything on the lower screen.
pub fn unfolded(p: &mut Pen, side: Side, look: &Look) {
    if side == Side::Bottom && look.notes.shows() {
        on_screen(p, side, look, |p, v| look.notes.draw(p, v.hold, (v.dx, v.dy)));
    }
}
/// One screen of it, over the mat. What can be touched on it goes into `links`, in points of the paper.
pub fn book(p: &mut Pen, side: Side, h: &Held, look: &Look, links: &mut Links) {
    let night = stock(h) == Stock::Black;
    let wide = if side == Side::Top { 400.0 } else { 320.0 };
    if night {
        p.l.rect(Rect::new(0.0, 0.0, wide, 240.0), Rgba([0, 0, 0, 120]), 0.0);
    }
    on_screen(p, side, look, |p, v| spread(p, v, h, look, links));
}
fn spread(p: &mut Pen, v: View, h: &Held, look: &Look, links: &mut Links) {
    let (r, hinge, low) = v.hold.paper();
    kit::shadow(p, Rect::new(v.dx, v.dy, r + EDGE, low), 4.0);
    links.clear();
    let (over, under) = h.turning();
    if look.zoom.0 > 0.0 {
        return zoomed(p, v, h, look);
    }
    let Some(turn) = &h.turn else {
        page(p, v, h, look, under, 0.0, (-FAR, 600.0), links);
        strips(p, v, look, under, (-FAR, 600.0));
        p.l.clip(None);
        return;
    };
    // the paper is folded along `f`; the edge that goes over has come to `e`
    let f = r - turn.t * (r - hinge);
    let e = 2.0 * f - r;
    page(p, v, h, look, under, 0.0, (f, 600.0), links);
    strips(p, v, look, under, (f, 600.0));
    links.clear();
    page(p, v, h, look, over, 0.0, (-FAR, e), links);
    strips(p, v, look, over, (-FAR, e));
    links.clear();
    clip(p, v, (-FAR, 600.0));
    let much = (turn.t * 6.0).min(1.0) * ((1.0 - turn.t) * 6.0).min(1.0);
    let line = |x: f32, w: f32| Rect::new(x + v.dx, v.dy, w, low);
    // its shadow on the page under it and on the page it comes over
    across(p.l, line(f, 22.0), DARK.fade(0.34 * much), DARK.fade(0.0));
    across(p.l, line(e - 12.0, 12.0), DARK.fade(0.0), DARK.fade(0.22 * much));
    // the other side of the sheet: blank, or the next left page of a spread
    if v.hold != Hold::Flat && turn.t > 0.0 {
        page(p, View { column: 0, ..v }, h, look, under, e - EDGE, (e, f), links);
        links.clear();
        clip(p, v, (-FAR, 600.0));
    } else {
        clip(p, v, (e, f));
        paper(p, v, stock(h), (e, f), e);
        clip(p, v, (-FAR, 600.0));
    }
    // round where it bends: bright on the back of the curve, dark in it
    let bend = (f - e).min(46.0);
    let (lit, dim) = if stock(h) == Stock::Black { (0.05, 0.4) } else { (0.5, 0.26) };
    across(p.l, line(f - bend, bend * 0.55), DARK.fade(0.0), DARK.fade(dim * 0.5 * much));
    across(p.l, line(f - bend * 0.45, bend * 0.25), DARK.fade(dim * 0.5 * much), Rgba::WHITE.fade(lit * much));
    across(p.l, line(f - bend * 0.2, bend * 0.2), Rgba::WHITE.fade(lit * much), DARK.fade(dim * much));
    p.l.rect(line(e, 1.0), DARK.fade(0.14), 0.0);
    p.l.clip(None);
}
/// The sticky notes look out at the edge of their page, as far as the page is seen.
fn strips(p: &mut Pen, v: View, look: &Look, of: Option<&alloc::sync::Arc<Printed>>, (a, b): (f32, f32)) {
    if let Some(of) = of.filter(|_| !look.bare) {
        clip(p, v, (a, b));
        look.notes.strips(p, of, v.hold, (v.dx, v.dy));
    }
}
fn clip(p: &mut Pen, v: View, (a, b): (f32, f32)) {
    p.l.clip(Some(Rect::new(a + v.dx, 0.0, (b - a).max(0.0), 480.0)));
}
/// Bare paper between two edges; `shift`: how far the sheet has been moved, and its grain with it
fn paper(p: &mut Pen, v: View, stock: Stock, (a, b): (f32, f32), shift: f32) {
    let (_, _, low) = v.hold.paper();
    let (x0, x1) = (a + v.dx, b + v.dx);
    let at = [(x0, v.dy), (x1, v.dy), (x0, v.dy + low), (x1, v.dy + low)];
    let (u0, u1) = (a - shift + 128.0, b - shift + 128.0);
    // the texture ends at 1024 repeats of its side
    let uv = [(u0, 0.0), (u1, 0.0), (u0, low), (u1, low)];
    p.l.quad(stock.tex(), Blend::Alpha, at, uv, [Rgba::WHITE; 4], [0.0; 4]);
}
/// What lies open there: edges, paper, print. Only between two places
#[allow(clippy::too_many_arguments)]
fn page(
    p: &mut Pen,
    v: View,
    h: &Held,
    look: &Look,
    of: Option<&alloc::sync::Arc<Printed>>,
    shift: f32,
    (a, b): (f32, f32),
    links: &mut Links,
) {
    if b <= a || b + v.dx <= 0.0 || a + v.dx >= 400.0 {
        return;
    }
    clip(p, v, (a, b));
    let (r, _, low) = v.hold.paper();
    let stock = stock(h);
    let ground = if v.hold != Hold::Flat && shift != 0.0 { (shift + EDGE, shift + 240.0) } else { (EDGE, r) };
    paper(p, v, stock, ground, shift);
    let x = v.dx + shift;
    if shift == 0.0 {
        edges(p, v, stock, of.map_or(h.share(h.anchor), |o| h.share(o.from)));
    }
    let dim = if stock == Stock::Black { 0.5 } else { 0.16 };
    if v.hold == Hold::Flat {
        across(p.l, Rect::new(x + EDGE, v.dy, 13.0, low), DARK.fade(dim), DARK.fade(0.0));
    } else if v.column == 0 {
        across(p.l, Rect::new(x + 216.0, v.dy, 24.0, low), DARK.fade(0.0), DARK.fade(dim * 1.5));
    } else {
        across(p.l, Rect::new(x + 240.0, v.dy, 24.0, low), DARK.fade(dim * 1.5), DARK.fade(0.0));
    }
    let ink = stock.ink();
    let Some(of) = of else {
        if let (Some(e), 0) = (h.failed, v.column) {
            let at = Rect::new(x + EDGE, v.dy + 100.0, r - EDGE, 24.0);
            let kind = h.book.ending().to_ascii_uppercase();
            let msg = if matches!(e, ft_base::Error::Io(_) | ft_base::Error::Missing | ft_base::Error::NoMemory) {
                why(e, p.words)
            } else {
                &kind
            };
            p.t.label(p.l, Font::Title, at, Align::Middle, ink, msg);
        } else if h.empty && v.column == 0 {
            let at = Rect::new(x + EDGE, v.dy + 100.0, r - EDGE, 24.0);
            let s = p.tr("빈 책", "Empty book");
            p.t.label(p.l, Font::Title, at, Align::Middle, ink, s);
        }
        return;
    };
    let mut print = Printer { set: &look.set, stock, pics: look.pics, found: h.found, links, at: None };
    let faint = print.faint();
    if !of.page.plates.is_empty() {
        for (i, &(_, id, size)) in of.page.plates.iter().enumerate() {
            let (out, over) = (i == 0 && broad(size), v.hold != Hold::Flat);
            if over && !out && i != v.column {
                continue;
            }
            let at = fit(size, v.hold.plate(i, size)).moved(x, v.dy);
            if out && !over {
                fold_out(p, v, stock, at.inset(-4.0));
            }
            let words = Rect { w: if out && over { 240.0 + x - at.x } else { at.w }, ..at };
            plate(p, look.pics, id, (at, words), print.light(), faint);
            if out && !over {
                creases(p, v, at.inset(-4.0));
            } else if out {
                // the paper bends down into the back of the book under the print too
                let half = |x: f32, a: f32, b: f32| (Rect::new(x, at.y, 14.0, at.h), DARK.fade(a), DARK.fade(b));
                let (r, a, b) = if v.column == 0 { half(x + 226.0, 0.0, 0.3) } else { half(x + 240.0, 0.3, 0.0) };
                across(p.l, r, a, b);
            }
        }
        number(p, v, &of.page.plates, x, faint);
        return;
    }
    if look.bare && v.column == 1 {
        return;
    }
    p.t.batang = look.batang;
    let (cx, cy) = v.hold.column(v.column);
    print.column(p, of, v.column, (x + cx, v.dy + cy));
    if v.hold == Hold::Flat && look.down > 0.0 && v.column == 1 {
        // on its way up the upper half is still on the lower screen
        let (cx, cy) = v.hold.column(0);
        print.column(p, of, 0, (x + cx, v.dy + cy));
    }
    p.t.batang = false;
    for l in print.links.iter_mut().filter(|_| shift == 0.0) {
        l.0 = l.0.moved(-v.dx, -v.dy);
    }
    let found = print.at;
    // the running head: the title at the left, how far one is at the right
    let (left, right) = if v.hold == Hold::Flat { (0, 0) } else { (0, 1) };
    let y = v.dy + 6.0;
    let set = look.set.wide;
    if v.column == left {
        let title = h.title();
        let title = kit::fitting(p.t, Font::Small, &title, set - 40.0);
        p.t.draw(p.l, Font::Small, x + cx, y, faint, &title);
    }
    if v.column == right {
        let much = if of.page.to.is_none() { 100 } else { (h.share(of.from) * 100.0) as u32 };
        let s = format!("{much}%");
        let w = p.t.width(Font::Small, &s) as f32;
        p.t.draw(p.l, Font::Small, x + cx + set - w, y, faint, &s);
    }
    if let (Some(at), true) = (found, look.circle > 0.0 && shift == 0.0) {
        kit::circle_with(p, at.inset(-4.0), 7, look.circle, kit::RED);
    }
}
/// A folded corner lies over everything on the page.
pub fn ear(p: &mut Pen, side: Side, h: &Held, look: &Look) {
    if side != Side::Bottom || look.hold != Hold::Flat || h.turn.is_some() || !h.marked() || look.zoom.0 > 0.0 {
        return;
    }
    let c = match stock(h) {
        Stock::Cream => Rgba::hex(0xF6EBCB),
        Stock::Black => Rgba::hex(0x6A6660),
        _ => Rgba::hex(0xF4F1EA),
    };
    p.l.sprite(&art::EAR, 286.0, 175.0 + look.down, c, 0.0);
}
/// A leaf that is broader than the book: it lies over it and over the desk beside it.
fn fold_out(p: &mut Pen, v: View, stock: Stock, at: Rect) {
    if v.column == 0 || at.y + at.h > 0.0 {
        kit::shadow(p, at, 2.0);
        kit::sheet_of(p, at, stock, kit::Ruling::Plain, 0.0);
    }
}
/// Where it was folded, at the edges of the book
fn creases(p: &mut Pen, v: View, at: Rect) {
    for x in [EDGE, v.hold.paper().0] {
        let x = x + v.dx;
        if at.x + 4.0 < x && x < at.x + at.w - 4.0 {
            across(p.l, Rect::new(x - 5.0, at.y, 5.0, at.h), DARK.fade(0.0), DARK.fade(0.16));
            across(p.l, Rect::new(x, at.y, 4.0, at.h), Rgba::WHITE.fade(0.3), Rgba::WHITE.fade(0.0));
        }
    }
}
/// The number of the page at its foot, as far as the pictures leave room for it
fn number(p: &mut Pen, v: View, plates: &[Plate], x: f32, ink: Rgba) {
    let (all, middle, foot) = match v.hold {
        Hold::Flat => (plates, (EDGE + v.hold.paper().0) / 2.0, 447.0),
        _ => (plates.get(v.column..=v.column).unwrap_or_default(), if v.column == 0 { 122.0 } else { 358.0 }, 316.0),
    };
    let (Some(first), Some(last)) = (all.first(), all.last()) else { return };
    let y = foot - 11.0;
    let low = |(i, q): (usize, &Plate)| {
        let at = fit(q.2, v.hold.plate(i, q.2));
        at.y + at.h
    };
    if plates.iter().enumerate().map(low).fold(0.0, f32::max) > y + 1.0 {
        return;
    }
    let s = if first.0 == last.0 { format!("{}", first.0 + 1) } else { format!("{}-{}", first.0 + 1, last.0 + 1) };
    let w = p.t.width(Font::Small, &s) as f32;
    p.t.draw(p.l, Font::Small, libm::roundf(x + middle - w / 2.0), v.dy + y, ink, &s);
}
/// `words`: where it says why there is no picture
fn plate(p: &mut Pen, pics: &Pics, id: u32, (at, words): (Rect, Rect), light: Rgba, faint: Rgba) {
    let over = pics.over(id);
    match pics.get(id) {
        Some(s) => {
            if over < 1.0 {
                p.l.rect(at, faint.fade(0.12), 0.0);
            }
            p.l.stretch(&s, at, light.fade(over), 0.0)
        }
        None => {
            p.l.rect(at, faint.fade(0.12), 0.0);
            if let Some(e) = pics.bad(id) {
                let s = no_picture(e, p.words);
                p.t.label(p.l, Font::Body, Rect { h: 24.0, y: at.y + 90.0, ..words }, Align::Middle, faint, s);
            }
        }
    }
}
/// The leaves that were read lie at the left, the others at the right; together they stay as thick as the book.
fn edges(p: &mut Pen, v: View, stock: Stock, share: f32) {
    let (r, _, low) = v.hold.paper();
    let left = libm::roundf(1.0 + share.clamp(0.0, 1.0) * 6.0);
    let c = if stock == Stock::Black { Rgba::hex(0x5C5850) } else { Rgba::WHITE };
    for (x, w) in [(EDGE - left, left), (r, EDGE - left)] {
        let (x, y) = (x + v.dx, v.dy);
        let at = [(x, y), (x + w, y), (x, y + low), (x + w, y + low)];
        let uv = [(0.0, 0.0), (w, 0.0), (0.0, low), (w, low)];
        p.l.quad(art::EDGES, Blend::Alpha, at, uv, [c; 4], [0.0; 4]);
    }
}
/// A picture larger than the screens; both show one piece of it.
fn zoomed(p: &mut Pen, v: View, h: &Held, look: &Look) {
    paper(p, v, stock(h), (EDGE, v.hold.paper().0), 0.0);
    let (t, which, to) = look.zoom;
    let Some(&(_, id, size)) = h.plates().get(which) else { return };
    let from = fit(size, v.hold.plate(which, size));
    let mid = |a: f32, b: f32| a + (b - a) * kit::ease(t);
    let at = Rect::new(mid(from.x, to.x), mid(from.y, to.y), mid(from.w, to.w), mid(from.h, to.h));
    let light = if stock(h) == Stock::Black { Rgba::hex(0xC4C2BC) } else { Rgba::WHITE };
    let at = at.moved(v.dx, v.dy);
    plate(p, look.pics, id, (at, at), light, kit::FAINT);
}
/// Where a place on the glass of the lower screen lies on the paper
pub fn on_paper(hold: Hold, (x, y): (f32, f32)) -> (f32, f32) {
    match hold {
        Hold::Flat => (x, y + 240.0),
        // the lower screen is the right page
        Hold::Left => (y + 240.0, 320.0 - x),
        Hold::Right => (240.0 - y, x),
    }
}
