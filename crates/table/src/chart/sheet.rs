// SPDX-License-Identifier: GPL-3.0-only
//! The sheet on the lower screen: every song of the month in its order, not only the five that got onto the poster. What is on the
//! card can be played from there.
use super::Month;
use crate::kit::{self, Pen, Ruling, Stock};
use alloc::format;
use ft_draw::{Font, Rect, Rgba};
use ft_view::{model::Playing, scene::Moment, Setting};

/// Where the lines are, and how much paper there is above and below them
const TOP: f32 = 45.0;
pub const LONG: f32 = 120.0;
const EDGE: f32 = 4.0;

pub fn high(m: &Moment) -> f32 {
    if m.model.setting(Setting::Letters) == 1 {
        30.0
    } else {
        24.0
    }
}
/// The lines. `beside`: things that were made lie at the right.
pub fn lines(beside: bool) -> Rect {
    Rect::new(8.0, TOP, if beside { 178.0 } else { 304.0 }, LONG)
}
pub fn end(m: &Moment, n: usize) -> f32 {
    (n as f32 * high(m) - LONG).max(0.0)
}
pub(super) fn hit(m: &Moment, o: &Month, (x, y): (f32, f32)) -> Option<usize> {
    let i = libm::floorf((y - TOP + o.roll.at) / high(m));
    (lines(!o.made.is_empty()).has(x, y) && i >= 0.0 && (i as usize) < o.songs.len()).then_some(i as usize)
}
/// `x`: how far it is pushed aside. `chosen`: the line that the buttons are on
pub(super) fn draw(p: &mut Pen, o: &Month, x: f32, chosen: Option<usize>) {
    let r = lines(!o.made.is_empty()).moved(x, 0.0);
    kit::paper(p, Rect::new(r.x, r.y - EDGE, r.w, r.h + 2.0 * EDGE), Stock::White, Ruling::Plain, 0.0);
    let h = high(p.m);
    let left = r.x.max(0.0);
    p.l.clip(Some(Rect::new(left, r.y, (r.x + r.w).min(320.0) - left, r.h)));
    for i in 0..(LONG / h) as usize + 1 {
        let y = r.y + (i as f32 + 1.0) * h - libm::roundf(o.roll.at % h) - 1.0;
        p.l.rect(Rect::new(r.x + 8.0, y, r.w - 16.0, 1.0), Rgba([120, 150, 180, 80]), 0.0);
    }
    let first = (o.roll.at / h).max(0.0) as usize;
    let seen = first..(first + (LONG / h) as usize + 2).min(o.songs.len());
    let now = Some(p.m.model.now()).filter(|n| n.state != Playing::Nothing).map(|n| n.id);
    let size = p.size();
    let wide = |p: &Pen, s: &str| p.t.width(Font::Pen, s) as f32 * size;
    // the numbers have room for three digits only when there are so many
    let from = r.x + if o.songs.len() > 99 { 16.0 + 24.0 * size } else { 16.0 + 16.0 * size };
    p.turn(2.0 * r.x + r.w);
    for i in seen {
        let (s, id) = (&o.songs[i], o.ids.get(i).copied().flatten());
        let gone = id.is_none() && o.is_through();
        let y = libm::roundf(r.y + i as f32 * h - o.roll.at);
        let top = kit::line_in(p, y, h);
        let number = format!("{}", i + 1);
        let long = wide(p, &number);
        p.hand_to(size, (from - 7.0 - long, top), 0.0, long, if gone { kit::FAINT } else { kit::RED }, &number);
        let times = format!("{}", s.count);
        let long = wide(p, &times);
        let end = r.x + r.w - 12.0 - long;
        p.hand_to(size, (end, top), 0.0, long, kit::PENCIL, &times);
        let (name, room) = (super::title(s), end - 10.0 - from);
        p.hand_to(size, (from, top), 0.0, room, if gone { kit::FAINT } else { kit::BLUE }, name);
        let long = wide(p, name).min(room);
        if long + 52.0 < room && !s.artist.is_empty() {
            let artist = kit::fitting(p.t, Font::Pen, &s.artist, (room - long - 12.0) / 0.8);
            p.write_large(Font::Pen, (from + long + 12.0, top + 3.0), 0.0, 0.8, kit::FAINT, &artist);
        }
        if gone {
            kit::stroke(
                p,
                (from - 2.0, y + h * 0.52),
                (from + long + 2.0, y + h * 0.5),
                i as u32 + 3,
                1.0,
                kit::PENCIL,
            );
        } else if id.is_some() && id == now {
            kit::stroke(p, (from, y + h - 4.0), (from + long, y + h - 4.5), i as u32, 1.0, kit::RED);
        }
        if chosen == Some(i) {
            kit::circle(p, Rect::new(from - 5.0, y + 2.0, long + 10.0, h - 4.0), i as u32, 1.0);
        }
    }
    p.turn_back();
    p.l.clip(None);
}
