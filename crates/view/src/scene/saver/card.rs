// SPDX-License-Identifier: MIT
//! The song on an index card that stands in a block of wood: the cover held by paper corners, the names, and along the upper
//! edge a printed scale of the song's minutes with a small steel clip that rides on it.
use super::{paint::*, Thing, Tick};
use crate::{
    art::savers as art,
    model::{Intents, Now, Playing},
    scene::Moment,
    words::time,
};
use alloc::format;
use ft_draw::{Align, Blend, Font, Rect, Rgba, Sprite, Tex};
use ft_text::turn;

const CARD: Rect = Rect::new(30.0, 13.0, 340.0, 186.0);
/// The scale: 0:00 to the end of the song
const SCALE: (f32, f32) = (50.0, 300.0);
const PHOTO: Rect = Rect::new(47.0, 51.0, 128.0, 128.0);
/// The column of the names
const LEFT: f32 = 194.0;
const WIDE: f32 = 160.0;

#[derive(Default)]
pub struct Card {
    /// What was drawn: second of the song, minute of the day, day
    seen: (u32, u32, i32),
    rest: u32,
}
impl Thing for Card {
    fn step(&mut self, m: &Moment, now: &Tick, _: &mut Intents) -> bool {
        let n = m.model.now();
        self.rest = if n.state == Playing::Yes { 1000 - n.ms % 1000 } else { u32::MAX };
        let seen = (n.ms / 1000, now.date.hour as u32 * 60 + now.date.min as u32, now.date.days());
        core::mem::replace(&mut self.seen, seen) != seen
    }
    fn rest(&self) -> u32 {
        self.rest
    }
    fn draw(&mut self, p: &mut Pen) {
        let lamp = Lamp { x: 150.0, y: 60.0, reach: 230.0 };
        p.room(lamp, CARD.inset(2.0));
        p.table(lamp);
        p.shadow(Rect::new(82.0, 200.0, 256.0, 38.0), 0.7, 1.0);
        let paper = p.paint.paper;
        p.l.nine(&art::CARD, CARD, paper, 0.0);
        p.written(print);
        stamp(p);
        photo(p);
        // the lamp stands at the left: the card gets darker to the right and to the table
        let warm = Rgba::hex(0xFFEED2);
        let far = Rgba::hex(0xB4A6A8);
        let r = CARD.inset(1.0);
        let at = [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h - 1.0), (r.x + r.w, r.y + r.h - 1.0)];
        p.l.quad(
            Tex::NONE,
            Blend::Multiply,
            at,
            [(0.0, 0.0); 4],
            [warm, warm.mix(far, 0.55), warm.mix(far, 0.45), far],
            [0.0; 4],
        );
        let there = p.between(|_, n| (n.len_ms > 0) as u8 as f32);
        if there > 0.0 {
            let part = p.between(|_, n| (n.ms as f32 / n.len_ms.max(1) as f32).min(1.0));
            let x = libm::roundf(SCALE.0 + SCALE.1 * part) - 7.0;
            p.l.sprite(&art::SIGNAL, x, CARD.y - 6.0, p.paint.body.mix(warm, 0.12).fade(there), 0.0);
        }
        // the front lip of the block holds the card
        let (near, away) = (lamp.at(120.0, 190.0, p.paint.wood), lamp.at(330.0, 210.0, p.paint.wood));
        p.shadow(Rect::new(96.0, 184.0, 208.0, 16.0), 0.35, 0.0);
        p.blend(&art::BLOCK, 105.0, 190.0, [near, near.mix(away, 0.6), near.mix(away, 0.5), away], 0.0);
    }
}
/// Everything about the song that is printed and typed on the paper
fn print(p: &mut Pen, now: &Now, seen: f32) {
    let faint = p.paint.paper.mix(p.paint.note, 0.42).fade(seen);
    let (ink, note) = (p.paint.ink.fade(seen), p.paint.note.fade(seen));
    if now.len_ms > 0 {
        // a stroke for every ten seconds of a song, for every minute of an hour
        let step = [10_000, 60_000, 600_000][(now.len_ms > 600_000) as usize + (now.len_ms > 7_200_000) as usize];
        for i in 0..=now.len_ms / step {
            let long = i % 6 == 0;
            let x = SCALE.0 + SCALE.1 * (i * step) as f32 / now.len_ms as f32;
            p.l.rect(Rect::new(libm::roundf(x), CARD.y + 4.0, 1.0, if long { 9.0 } else { 5.0 }), note, 0.0);
        }
        p.l.rect(Rect::new(SCALE.0, CARD.y + 3.0, SCALE.1 + 1.0, 1.0), note, 0.0);
        for i in 0..=now.len_ms / (step * 6) {
            let x = SCALE.0 + SCALE.1 * (i * step * 6) as f32 / now.len_ms as f32;
            let r = Rect::new(libm::roundf(x) - 12.0, CARD.y + 14.0, 25.0, 11.0);
            p.text(Font::Small, r, Align::Middle, note, &format!("{}", i * step / 10_000));
        }
    }
    // title in one or two lines, then the names on ruled lines
    let title = if now.title.is_empty() { p.words.not_playing } else { now.title };
    let mut y = PHOTO.y - 1.0;
    for line in ft_text::wrap::title(title, &|c| p.t.letter(Font::Title, c), WIDE as i32, 2) {
        p.text(Font::Title, Rect::new(LEFT, y, WIDE, 18.0), Align::Left, ink, &turn::line(title, line));
        y += 19.0;
    }
    let mut names = [(now.artist, ink), (now.album_name, note)];
    if now.artist.is_empty() {
        // the empty line is the last one
        names.swap(0, 1);
    }
    for (text, c) in names {
        y += 4.0;
        p.l.rect(Rect::new(LEFT, y, WIDE, 1.0), faint, 0.0);
        y += 4.0;
        p.text(Font::Body, Rect::new(LEFT, y, WIDE, 14.0), Align::Left, c, text);
        y += 14.0;
    }
    y += 2.0;
    p.l.rect(Rect::new(LEFT, y, WIDE, 1.0), faint, 0.0);
    let low = PHOTO.y + PHOTO.h - 14.0;
    if now.len_ms > 0 {
        let r = Rect::new(LEFT, low, 80.0, 14.0);
        let (at, all) = (time(now.ms), time(now.len_ms));
        if now.len_ms < 600_000 {
            p.text(Font::Body, r, Align::Left, ink, &format!("{} / {}", &*at, &*all));
        } else {
            // longer ones have no room for both beside the stamp
            p.text(Font::Body, Rect { y: low - 15.0, ..r }, Align::Left, ink, &at);
            p.text(Font::Body, r, Align::Left, note, &all);
        }
    }
}
/// With the date and the hour
fn stamp(p: &mut Pen) {
    let r = Rect::new(LEFT + WIDE - 78.0, PHOTO.y + PHOTO.h - 43.0, 78.0, 46.0);
    let c = p.paint.note.fade(0.86);
    p.l.nine(&art::STAMP, r, c, 0.0);
    let d = p.date;
    p.text(Font::Title, Rect::new(r.x, r.y + 7.0, r.w, 18.0), Align::Middle, c, &format!("{}:{:02}", d.hour, d.min));
    p.text(
        Font::Small,
        Rect::new(r.x, r.y + 28.0, r.w, 11.0),
        Align::Middle,
        c,
        &format!("{}. {}. {}", d.year, d.month, d.day),
    );
}
/// The picture under its four corners
fn photo(p: &mut Pen) {
    let r = PHOTO;
    p.shadow(Rect::new(r.x - 5.0, r.y - 3.0, r.w + 12.0, r.h + 12.0), 0.35, 0.0);
    // only its white edge: what lies under the picture would cost as much as the picture
    let edge = r.inset(-3.0);
    for (x, y, w, h) in [
        (edge.x, edge.y, edge.w, 3.0),
        (edge.x, r.y + r.h, edge.w, 3.0),
        (edge.x, r.y, 3.0, r.h),
        (r.x + r.w, r.y, 3.0, r.h),
    ] {
        p.l.rect(Rect::new(x, y, w, h), Rgba::hex(0xFFFDF6), 0.0);
    }
    p.covers(|p, tex, seen| match tex {
        Some(tex) => p.l.stretch(&Sprite { tex, ..COVER }, r, Rgba::WHITE.fade(seen), 0.0),
        None => p.l.sprite(&art::SLEEVE, r.x, r.y, p.paint.body.mix(p.paint.paper, 0.45).fade(seen), 0.0),
    });
    let s = &art::CORNER;
    let (u, v, w) = (s.x as f32, s.y as f32, s.w as f32);
    for (right, low) in [(false, false), (true, false), (false, true), (true, true)] {
        let (x0, x1) = if right { (r.x + r.w + 5.0, r.x + r.w + 5.0 - w) } else { (r.x - 5.0, r.x - 5.0 + w) };
        let (y0, y1) = if low { (r.y + r.h + 5.0, r.y + r.h + 5.0 - w) } else { (r.y - 5.0, r.y - 5.0 + w) };
        let at = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
        p.l.quad(s.tex, Blend::Alpha, at, [(u, v), (u + w, v), (u, v + w), (u + w, v + w)], [Rgba::WHITE; 4], [0.0; 4]);
    }
}
