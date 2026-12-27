// SPDX-License-Identifier: MIT
//! The bar at the foot of the lower screen while a toy is out: back into the drawer, the song, its time, pause.
use crate::{
    art::cassette as art,
    kit,
    model::{Model, Playing},
    words, Intent,
};
use alloc::vec::Vec;
use ft_draw::{Align, Font, List, Rect, Rgba, Type};

pub const AT: Rect = Rect::new(6.0, 210.0, 308.0, 24.0);
pub const CREAM: Rgba = Rgba::hex(0xFAF2E2);
const GREEN: Rgba = Rgba::hex(0x224A3E);

/// A plate of the same kind: for the signs that some toys have over the lower screen
pub fn plate(l: &mut List, at: Rect) {
    l.nine(&art::SOFT, at.inset(-7.0).moved(0.0, 2.0), Rgba([6, 26, 24, 120]), 0.0);
    l.nine(&art::ROUND, at, GREEN, 0.0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Back,
    Pause,
}
/// Where the word of the way back begins, and the most room it gets
const WORD: (f32, f32) = (25.0, 72.0);
/// Where the way back ends. The hand is looked at without letters to measure by: guessed from how many there are.
fn end(word: &str) -> f32 {
    let one = |c: char| match c {
        ..'\u{370}' => 8.3,
        ..'\u{1100}' => 10.0,
        _ => 12.0,
    };
    let wide: f32 = word.chars().map(one).sum();
    (WORD.0 + wide).clamp(64.0, WORD.0 + WORD.1)
}
impl Button {
    /// The button under a finger. It counts when the finger is lifted from the same one.
    pub fn at((x, y): (f32, f32), m: &dyn Model) -> Option<Button> {
        match x {
            _ if y < 206.0 => None,
            x if x < end(m.words().drawer) => Some(Button::Back),
            x if x >= 280.0 => Some(Button::Pause),
            _ => None,
        }
    }
}
/// The button on the right was pressed. Without a song there is none.
pub fn pause(m: &dyn Model, out: &mut Vec<Intent>) {
    if m.now().state != Playing::Nothing {
        out.push(Intent::Toggle);
    }
}
/// The left end of the bar alone, with a word of the page, while there is nothing to be said of a song
pub fn draw_back(l: &mut List, t: &mut Type, pressed: bool, word: &str) {
    let at = Rect { w: 31.0 + t.width(Font::Body, word) as f32, ..AT };
    l.nine(&art::SOFT, at.inset(-7.0).moved(0.0, 2.0), Rgba([6, 26, 24, 120]), 0.0);
    l.nine(&art::ROUND, at, GREEN, 0.0);
    let c = if pressed { CREAM.mix(GREEN, 0.4) } else { CREAM };
    l.sprite(&art::ARROW, 14.0, at.y + 7.0, c, 0.0);
    t.label(l, Font::Body, Rect::new(WORD.0, at.y, at.w, at.h), Align::Left, c, word);
}
/// `seen`: seconds since the song or the toy appeared. `down`: points below its place, while it comes up. Returns for how many
/// seconds a long title stays as it is.
pub fn draw(l: &mut List, t: &mut Type, m: &dyn Model, pressed: Option<Button>, seen: f32, down: f32) -> f32 {
    let at = AT.moved(0.0, down);
    let now = m.now();
    let words = m.words();
    let drawer = words.drawer;
    l.nine(&art::SOFT, at.inset(-7.0).moved(0.0, 2.0), Rgba([6, 26, 24, 120]), 0.0);
    l.nine(&art::ROUND, at, GREEN, 0.0);
    let c = if pressed == Some(Button::Back) { CREAM.mix(GREEN, 0.4) } else { CREAM };
    l.sprite(&art::ARROW, 14.0, at.y + 7.0, c, 0.0);
    t.label(l, Font::Body, Rect::new(WORD.0, at.y, WORD.1, at.h), Align::Left, c, drawer);
    let x = WORD.0 + (t.width(Font::Body, drawer) as f32).min(WORD.1) + 8.0;
    l.rect(Rect::new(x, at.y + 6.0, 1.0, 12.0), CREAM.fade(0.35), 0.0);
    if now.state == Playing::Nothing {
        let room = Rect::new(x + 10.0, at.y, at.x + at.w - x - 20.0, at.h);
        t.label(l, Font::Body, room, Align::Left, CREAM.fade(0.6), words.not_playing);
        return kit::STILL;
    }
    let time = words::time(now.ms);
    let w = t.width(Font::Body, &time) as f32;
    t.label(l, Font::Body, Rect::new(281.0 - w, at.y, w, at.h), Align::Left, CREAM.fade(0.8), &time);
    let c = if pressed == Some(Button::Pause) { CREAM.mix(GREEN, 0.4) } else { CREAM };
    l.sprite(&art::DISC, 289.0, at.y + 2.0, c, 0.0);
    match now.state {
        Playing::Paused => l.sprite(&art::PLAY, 296.0, at.y + 7.0, GREEN, 0.0),
        _ => l.sprite(&art::PAUSE, 295.0, at.y + 8.0, GREEN, 0.0),
    }
    kit::text(
        l,
        t,
        Font::Body,
        Rect::new(x + 10.0, at.y + 6.0, 261.0 - w - x, 14.0),
        Align::Left,
        CREAM,
        now.title,
        seen,
    )
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    /// The whole word of the way back is seen, and answers to the hand, in every language that has been translated.
    #[test]
    fn the_way_back_has_room_for_its_word() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let mut t = Type::new();
        t.add(Font::Body, std::fs::read(std::format!("{root}/assets/fonts/body.ftf")).unwrap()).unwrap();
        let files = std::fs::read_dir(std::format!("{root}/lang")).unwrap().map(|f| f.unwrap().path());
        let mut words = std::vec![std::string::String::from("서랍"), "Drawer".into()];
        for file in files.filter(|f| f.extension().is_some_and(|e| e == "tsv") && !f.ends_with("words.tsv")) {
            let lines = std::fs::read_to_string(file).unwrap();
            let line = lines.lines().map(|l| l.split('\t').collect::<Vec<_>>()).find(|l| l.get(1) == Some(&"Drawer"));
            words.extend(line.and_then(|l| Some((*l.get(2)?).into())));
        }
        assert!(words.len() > 10);
        for word in words {
            let w = t.width(Font::Body, &word) as f32;
            assert!(w > 0.0 && w <= WORD.1 && WORD.0 + w <= end(&word) + 1.0, "{word}: {w}, {}", end(&word));
        }
    }
}
