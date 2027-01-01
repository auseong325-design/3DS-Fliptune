// SPDX-License-Identifier: MIT
//! Full-height playback. All three surfaces lie on the LCD plane in both eyes.
//! Keep the middle square free even when the volume, scan and sleep indicators change.
use crate::{
    art,
    build::{label, short, Stage},
    model::{Playing, Status},
    skin::Pen,
    words,
};
use ft_draw::{Align, Blend, Font, List, Rect, Rgba};

const SIDE: f32 = 240.0;
const LEFT: f32 = (400.0 - SIDE) * 0.5;
const RIGHT: f32 = LEFT + SIDE;
const FALLBACK: [u32; 2] = [0x17181A, 0xFFF6DE];

/// The margins, including their contact shadows, share one texture and one submission.
pub(crate) fn draw(p: &mut Pen, group: u16, sleeve: &Stage, louder: bool) {
    let now = p.m.model.now();
    let colours = if let Some(([a, b], colours)) = art::records::margins(group) {
        p.list.blend(Blend::Solid);
        p.list.sprite(&a, 0.0, 0.0, Rgba::WHITE, 0.0);
        p.list.sprite(&b, RIGHT, 0.0, Rgba::WHITE, 0.0);
        p.list.blend(Blend::Alpha);
        colours
    } else {
        // The small unthemed test player has no asset group.
        for x in [0.0, RIGHT] {
            p.list.rect(Rect::new(x, 0.0, LEFT, SIDE), Rgba::hex(FALLBACK[0]), 0.0);
        }
        FALLBACK
    };
    let r = Rect::new(LEFT, 0.0, SIDE, SIDE);
    let come = sleeve.fade;
    for (face, opacity) in [(sleeve.before.filter(|_| come < 1.0), 1.0), (sleeve.face, come)] {
        let Some(face) = face else { continue };
        if let Some((tex, uv)) = face.whole() {
            let at = [(LEFT, 0.0), (RIGHT, 0.0), (LEFT, SIDE), (RIGHT, SIDE)];
            p.list.quad(tex, Blend::Alpha, at, uv, [Rgba::WHITE.fade(opacity); 4], [0.0; 4]);
        } else {
            let name = if now.album_name.is_empty() { now.title } else { now.album_name };
            crate::scene::crates::sleeve(p.list, p.letters, r, [0.0; 2], face.papers(), name, opacity);
        }
    }
    let wheel = matches!(group, art::WHEEL | art::WHEELBLACK);
    let state = wheel.then_some(now.state);
    indicators(p, &p.m.model.status(), colours.map(Rgba::hex), state, louder);
}

fn block(l: &mut List, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
    l.rect(Rect::new(x, y, w, h), c, 0.0);
}
/// Short runs on the LCD grid. The small icons use the current ink colour and never need an extra texture.
fn icon(l: &mut List, x: f32, y: f32, c: Rgba, runs: &[[u8; 4]]) {
    for &[u, v, w, h] in runs {
        block(l, x + u as f32, y + v as f32, w as f32, h as f32, c);
    }
}
const PHONES: &[[u8; 4]] =
    &[[3, 0, 5, 1], [1, 1, 2, 1], [8, 1, 2, 1], [0, 2, 1, 6], [10, 2, 1, 6], [1, 5, 2, 4], [8, 5, 2, 4]];
const BOLT: &[[u8; 4]] =
    &[[3, 0, 2, 1], [2, 1, 2, 2], [1, 3, 2, 1], [0, 4, 6, 1], [3, 5, 2, 1], [2, 6, 2, 2], [1, 8, 2, 1]];
const MOON: &[[u8; 4]] =
    &[[2, 0, 2, 1], [1, 1, 2, 1], [0, 2, 2, 4], [2, 4, 1, 2], [3, 5, 2, 2], [1, 6, 2, 1], [5, 6, 3, 1], [2, 7, 5, 1]];
const BATTERY: &[[u8; 4]] = &[[0, 0, 18, 1], [0, 8, 18, 1], [0, 1, 1, 7], [17, 1, 1, 7], [18, 3, 2, 3]];
const SPEAKER: &[[u8; 4]] = &[[0, 3, 3, 4], [3, 2, 1, 6], [4, 1, 1, 8], [5, 0, 1, 10]];

fn strip(l: &mut List, x: f32, [bg, ink]: [Rgba; 2], opacity: f32) {
    block(l, x + 1.0, 26.0, 68.0, 18.0, bg.fade(0.96 * opacity));
    for u in [x, x + 69.0] {
        block(l, u, 27.0, 1.0, 16.0, bg.fade(0.96 * opacity));
    }
    block(l, x + 1.0, 43.0, 68.0, 1.0, ink.fade(0.24 * opacity));
}

/// The theme clock and battery fit on the first line even with the charger and phones.
/// Scanning and the timer have independent space, so a long translation cannot hide the cover.
fn indicators(p: &mut Pen, s: &Status, colours: [Rgba; 2], state: Option<Playing>, louder: bool) {
    let [bg, ink] = colours;
    let transport = matches!(state, Some(Playing::Yes | Playing::Paused));
    let line = Rect::new(4.0, 3.0, if transport { 57.0 } else { 70.0 }, 18.0);
    label(p, Font::Body, line, Align::Middle, ink, &words::clock(&s.date));
    match state {
        Some(Playing::Yes) => {
            for i in 0..5 {
                block(p.list, 56.0 + i as f32, 8.0 + i as f32, 1.0, (9 - 2 * i) as f32, ink);
            }
        }
        Some(Playing::Paused) => icon(p.list, 55.0, 8.0, ink, &[[0, 0, 2, 9], [5, 0, 2, 9]]),
        _ => {}
    }
    let space = if s.charging { 11 } else { 0 } + if s.plug { 16 } else { 0 };
    let x = 351.0 + (space / 2) as f32;
    icon(p.list, x, 8.0, ink, BATTERY);
    let low = s.battery <= 1 && !s.charging;
    let cell = if low {
        let [r, g, b, _] = bg.0;
        Rgba::hex(if u16::from(r) + u16::from(g) + u16::from(b) > 395 { 0xAD2518 } else { 0xFF995E })
    } else {
        ink
    };
    for i in 0..s.battery.min(5) {
        block(p.list, x + 2.0 + i as f32 * 3.0, 10.0, 2.0, 5.0, cell);
    }
    if s.charging {
        icon(p.list, x - 11.0, 8.0, ink, BOLT);
    }
    if s.plug {
        icon(p.list, x - space as f32, 8.0, ink, PHONES);
    }
    if s.sleep.is_some() || s.after_song {
        strip(p.list, 326.0, colours, 1.0);
        if let Some(minutes) = s.sleep {
            // A clock value is unambiguous even in languages with long unit names.
            let text = short(format_args!("{}:{:02}", minutes / 60, minutes % 60));
            let width = p.letters.width(Font::Small, &text) as f32;
            let start = 355.0 - libm::roundf(width * 0.5);
            icon(p.list, start, 31.0, ink, MOON);
            label(p, Font::Small, Rect::new(start + 12.0, 26.0, width + 1.0, 17.0), Align::Left, ink, &text);
        } else {
            icon(p.list, 350.0, 31.0, ink, MOON);
            icon(p.list, 362.0, 31.0, ink, &[[0, 1, 2, 6], [2, 2, 2, 4], [4, 3, 2, 2], [7, 0, 1, 8]]);
        }
    }
    if let Some((seen, found)) = s.scan.filter(|_| !louder) {
        strip(p.list, 4.0, colours, 1.0);
        let pair = short(format_args!("{seen}/{found}"));
        let wide = p.letters.width(Font::Small, &pair) > 61;
        if wide || seen == 0 {
            icon(
                p.list,
                9.0,
                31.0,
                ink,
                &[[0, 0, 2, 2], [0, 3, 2, 2], [0, 6, 2, 2], [3, 0, 5, 2], [3, 3, 5, 2], [3, 6, 5, 2]],
            );
            let count = if found == 0 && seen == 0 {
                short(format_args!("…"))
            } else {
                short(format_args!("{}", if seen == 0 { found } else { seen }))
            };
            label(p, Font::Small, Rect::new(18.0, 26.0, 53.0, 17.0), Align::Middle, ink, &count);
        } else {
            label(p, Font::Small, Rect::new(6.0, 26.0, 66.0, 17.0), Align::Middle, ink, &pair);
        }
    }
}

pub(crate) fn volume(l: &mut List, group: u16, loud: u8, t: f32) {
    let colours = art::records::margins(group).map_or(FALLBACK, |(_, c)| c).map(Rgba::hex);
    let ink = colours[1];
    strip(l, 4.0, colours, t);
    icon(l, 8.0, 30.0, ink.fade(t), SPEAKER);
    for (i, threshold) in [1, 32].into_iter().enumerate() {
        if loud >= threshold {
            block(l, 15.0 + 2.0 * i as f32, 33.0 - i as f32, 1.0, 4.0 + 2.0 * i as f32, ink.fade(t));
        }
    }
    for i in 0..16 {
        let level = (loud as f32 * 16.0 / 63.0 - i as f32).clamp(0.0, 1.0);
        block(l, 22.0 + 3.0 * i as f32, 31.0, 2.0, 8.0, ink.fade(t * (0.24 + level * 0.76)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cover_uses_two_guarded_strips_from_the_shelf_texture() {
        assert_eq!((LEFT, RIGHT), (80.0, 320.0));
        assert_eq!(RIGHT + LEFT, 400.0);
        for (number, _) in crate::skin::offers() {
            let group = crate::skin::theme(number).group();
            let (pair, ink) = art::records::margins(group).unwrap();
            assert_ne!(ink[0], ink[1]);
            for (i, side) in pair.iter().enumerate() {
                let old = art::records::panel(group, i == 1).unwrap();
                assert_eq!(old.tex, side.tex);
                assert_eq!((side.w, side.h, side.y), (LEFT as u16, SIDE as u16, old.y));
                assert!(old.x + old.w + 4 <= side.x && side.x + side.w + 4 <= 512);
                assert!(side.y >= 4 && side.y + side.h + 4 <= 512);
                assert_eq!((side.x | side.y | side.w | side.h) & 3, 0);
            }
        }
    }
}
