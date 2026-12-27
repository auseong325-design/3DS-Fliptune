// SPDX-License-Identifier: GPL-3.0-only
//! The chart itself, on the upper screen. Four ways to lay it out, which take turns from month to month.
use super::Month;
use crate::{
    art::chart as art,
    kit::{self, Pen, Ruling, Stock},
    made::{self, Way},
};
use alloc::format;
use ft_draw::{Font, Rect, Rgba, Sprite};
use ft_drawer::heard::Heard;

/// Songs on it
pub const ROWS: usize = 5;
const NUMBERS: [&Sprite; ROWS] = [&art::NO1, &art::NO2, &art::NO3, &art::NO4, &art::NO5];
const SHEET: Rect = Rect::new(10.0, 8.0, 380.0, 224.0);

/// Places are those of the screen.
struct Spot {
    /// Middle of the number, and its size
    no: (f32, f32, f32),
    /// Middle of the cover, half its side, how it is turned
    cover: (f32, f32, f32, f32),
    text: Text,
}
#[derive(Clone, Copy)]
enum Text {
    /// Left end and top of the title, and where the line ends: there stands how often
    Line(f32, f32, f32),
    /// Below the title: left end, top, width
    Two(f32, f32, f32),
    /// The same around a middle, with letters of this size
    Under(f32, f32, f32, f32),
}
use Text::*;
struct Plan {
    stock: Stock,
    /// Left end and top of the name of the month
    head: (f32, f32),
    /// Where the year stands if not beside it, and how much room the name then has
    year: Option<(f32, f32, f32)>,
    numbers: Rgba,
    title: Rgba,
    star: Option<(f32, f32, f32)>,
    /// Right end and top of what was heard altogether
    total: (f32, f32),
    spots: [Spot; ROWS],
}
const fn spot(no: (f32, f32, f32), cover: (f32, f32, f32, f32), text: Text) -> Spot {
    Spot { no, cover, text }
}
const CHALK: Rgba = Rgba::hex(0xF1EDE2);
const YELLOW: Rgba = Rgba::hex(0xF3C94B);
const GREEN: Rgba = Rgba::hex(0x2F6B4F);
static PLANS: [Plan; 4] = [
    // five lines
    Plan {
        stock: Stock::White,
        head: (28.0, 14.0),
        year: None,
        numbers: kit::RED,
        title: kit::BLUE,
        star: None,
        total: (372.0, 26.0),
        spots: [
            spot((40.0, 73.0, 0.62), (76.0, 72.0, 15.0, -0.03), Line(104.0, 60.0, 372.0)),
            spot((40.0, 107.0, 0.6), (76.0, 107.0, 14.0, 0.04), Line(104.0, 95.0, 372.0)),
            spot((40.0, 141.0, 0.6), (76.0, 141.0, 14.0, -0.02), Line(104.0, 129.0, 372.0)),
            spot((40.0, 175.0, 0.6), (76.0, 175.0, 14.0, 0.03), Line(104.0, 163.0, 372.0)),
            spot((40.0, 209.0, 0.6), (76.0, 209.0, 14.0, -0.04), Line(104.0, 197.0, 372.0)),
        ],
    },
    // the first one large at the left
    Plan {
        stock: Stock::Cream,
        head: (212.0, 11.0),
        year: None,
        numbers: kit::INK,
        title: kit::BLUE,
        star: Some((40.0, 46.0, 0.8)),
        total: (194.0, 16.0),
        spots: [
            spot((40.0, 46.0, 0.86), (104.0, 98.0, 56.0, -0.035), Under(104.0, 168.0, 164.0, 1.2)),
            spot((212.0, 72.0, 0.62), (248.0, 72.0, 17.0, 0.04), Two(276.0, 53.0, 104.0)),
            spot((212.0, 114.0, 0.62), (248.0, 114.0, 17.0, -0.03), Two(276.0, 95.0, 104.0)),
            spot((212.0, 156.0, 0.62), (248.0, 156.0, 17.0, 0.02), Two(276.0, 137.0, 104.0)),
            spot((212.0, 198.0, 0.62), (248.0, 198.0, 17.0, -0.04), Two(276.0, 179.0, 104.0)),
        ],
    },
    // white pencil on black paper, the first one at the right
    Plan {
        stock: Stock::Black,
        head: (26.0, 14.0),
        year: None,
        numbers: YELLOW,
        title: CHALK,
        star: None,
        total: (376.0, 212.0),
        spots: [
            spot((228.0, 48.0, 1.0), (308.0, 92.0, 54.0, 0.04), Under(302.0, 162.0, 160.0, 1.2)),
            spot((34.0, 74.0, 0.62), (70.0, 74.0, 16.0, -0.04), Two(98.0, 55.0, 112.0)),
            spot((34.0, 115.0, 0.62), (70.0, 115.0, 16.0, 0.03), Two(98.0, 96.0, 112.0)),
            spot((34.0, 156.0, 0.62), (70.0, 156.0, 16.0, -0.02), Two(98.0, 137.0, 112.0)),
            spot((34.0, 197.0, 0.62), (70.0, 197.0, 16.0, 0.04), Two(98.0, 178.0, 112.0)),
        ],
    },
    // as on a shelf: one in the middle, one on each side, two below
    Plan {
        stock: Stock::Kraft,
        head: (24.0, 12.0),
        year: Some((342.0, 16.0, 98.0)),
        numbers: GREEN,
        title: kit::INK,
        star: Some((162.0, 36.0, 0.72)),
        total: (262.0, 157.0),
        spots: [
            spot((162.0, 36.0, 0.74), (214.0, 60.0, 40.0, 0.02), Under(214.0, 107.0, 120.0, 1.0)),
            spot((30.0, 74.0, 0.62), (76.0, 86.0, 27.0, -0.05), Under(78.0, 118.0, 118.0, 1.0)),
            spot((292.0, 62.0, 0.62), (336.0, 76.0, 27.0, 0.05), Under(334.0, 108.0, 104.0, 1.0)),
            spot((30.0, 196.0, 0.62), (66.0, 196.0, 18.0, 0.03), Two(94.0, 177.0, 104.0)),
            spot((216.0, 196.0, 0.62), (252.0, 196.0, 18.0, -0.03), Two(280.0, 177.0, 100.0)),
        ],
    },
];
/// `x`: how far it is pushed aside
pub(super) fn draw(p: &mut Pen, o: &Month, x: f32) {
    let (year, month) = o.when;
    let plan = &PLANS[(year as usize * 12 + month as usize) % PLANS.len()];
    kit::paper(p, SHEET.moved(x, 0.0), plan.stock, Ruling::Plain, 0.0);
    let ink = plan.stock.ink();
    kit::tape(p, (x + 44.0, 9.0), -0.5, month as u32);
    kit::tape(p, (x + 356.0, 9.0), 0.45, month as u32 + 1);
    let (hx, hy) = (x + plan.head.0, plan.head.1);
    let name = p.words.months[(month.clamp(1, 12) - 1) as usize];
    let wide = p.t.width(Font::Pen, name) as f32;
    let size = plan.year.map_or(1.5, |y| (y.2 / wide.max(1.0)).min(1.5));
    p.write_large(Font::Pen, (hx, hy + 14.0 * (1.5 - size)), 0.0, size, plan.numbers, name);
    let wide = wide * size;
    let (yx, yy) = plan.year.map_or((hx + wide + 12.0, hy + 9.0), |y| (x + y.0, y.1));
    p.write(Font::Pen, (yx, yy), 0.0, ink.fade(0.7), &format!("{year}"));
    p.l.stretch(&art::LINE, Rect::new(hx - 4.0, hy + 31.0, wide + 14.0, 9.0), plan.numbers.fade(0.85), 0.0);
    if o.total.1 > 0 {
        let (days, times) = o.total;
        let all = often(p, days, times);
        let wide = p.t.width(Font::Pen, &all) as f32 * 0.75;
        p.write_large(Font::Pen, (x + plan.total.0 - wide, plan.total.1), 0.0, 0.75, ink.fade(0.75), &all);
    }
    // one sort after the other, so that the chip changes its texture as seldom as possible
    for (i, s) in plan.spots.iter().enumerate() {
        let (cx, cy, half, turn) = s.cover;
        if i < o.songs.len() {
            made::cover(p, o.album(p.m.model, i), Way::lying((x + cx, cy), turn), half, 1.0);
        } else {
            empty(p, x + cx, cy, half, i as u32, ink.fade(0.35));
        }
    }
    // the star is stuck onto the corner of the cover
    if let Some((sx, sy, size)) = plan.star {
        p.l.turned(&art::STAR, x + sx, sy, 0.1, size, Rgba::WHITE, 0.0);
    }
    for (i, s) in plan.spots.iter().enumerate() {
        p.l.turned(NUMBERS[i], x + s.no.0, s.no.1, 0.0, s.no.2, plan.numbers, 0.0);
    }
    for (i, s) in plan.spots.iter().enumerate() {
        words(p, o.songs.get(i), s.text, x, plan.title, ink, i as u32);
    }
}
/// The place of a cover that is still missing, drawn with a pencil
fn empty(p: &mut Pen, x: f32, y: f32, h: f32, seed: u32, c: Rgba) {
    for (k, (a, b)) in
        [((-h, -h), (h, -h)), ((h, -h), (h, h)), ((h, h), (-h, h)), ((-h, h), (-h, -h))].into_iter().enumerate()
    {
        kit::stroke(p, (x + a.0, y + a.1), (x + b.0, y + b.1), seed * 4 + k as u32, 1.0, c);
    }
}
fn words(p: &mut Pen, song: Option<&Heard>, text: Text, x: f32, title: Rgba, ink: Rgba, seed: u32) {
    let Some(h) = song else {
        let (a, b, y) = match text {
            Line(a, y, end) => (a, end - 90.0, y + 20.0),
            Two(a, y, w) => (a, a + w, y + 24.0),
            Under(mid, y, w, _) => (mid - w * 0.4, mid + w * 0.4, y + 22.0),
        };
        return kit::stroke(p, (x + a, y), (x + b, y), seed + 7, 1.0, ink.fade(0.35));
    };
    let often = often(p, h.on_days(), h.count);
    let name = super::title(h);
    let wide = |p: &Pen, s: &str| p.t.width(Font::Pen, s) as f32;
    match text {
        Line(a, y, end) => {
            let w = wide(p, &often) * 0.8;
            p.write_large(Font::Pen, (x + end - w, y + 3.0), 0.0, 0.8, ink.fade(0.75), &often);
            let room = end - w - 14.0 - a;
            p.hand((x + a, y), 0.0, room, title, name);
            let used = wide(p, name).min(room) + 12.0;
            if used + 40.0 < room && !h.artist.is_empty() {
                let artist = kit::fitting(p.t, Font::Pen, &h.artist, (room - used) / 0.8);
                p.write_large(Font::Pen, (x + a + used, y + 3.0), 0.0, 0.8, ink.fade(0.55), &artist);
            }
        }
        Two(a, y, w) => {
            p.hand((x + a, y), 0.0, w, title, name);
            p.write_large(Font::Pen, (x + a, y + 21.0), 0.0, 0.75, ink.fade(0.75), &often);
        }
        Under(mid, y, w, size) => {
            let full = wide(p, name) * size;
            if full <= w {
                p.write_large(Font::Pen, (x + mid - full / 2.0, y), 0.0, size, title, name);
            } else {
                p.hand((x + mid - wide(p, name).min(w) / 2.0, y), 0.0, w, title, name);
            }
            let half = wide(p, &often) * 0.375;
            p.write_large(Font::Pen, (x + mid - half, y + 22.0 * size), 0.0, 0.75, ink.fade(0.75), &often);
        }
    }
}
/// On how many days, and how many times
fn often(p: &Pen, days: u32, times: u32) -> alloc::string::String {
    let days = p.words.trn("{0}일간", "{0} day|{0} days", days); // tr: on how many days a song was heard
    let times = p.words.trn("{0}번", "{0} time|{0} times", times); // tr: how many times a song was heard
    p.words.trf("{0} {1}", "{0}, {1}", &[&days, &times]) // tr: a song was heard on {0} = 3 days, {1} = 12 times
}
