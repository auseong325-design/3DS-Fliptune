// SPDX-License-Identifier: GPL-3.0-only
//! The lower screen while a film is on: the tape between its two reels, on which one looks for a place, and the remote.
use super::{above::wound, shelf::clock};
use crate::{
    art::film as art,
    kit::{self, Feel, Pen, Side},
};
use alloc::{format, string::String};
use ft_draw::{Align, Blend, Font, Rect, Rgba, Sprite, Tex};
use ft_view::{model::Pair, words::Words};

/// Where the tape can be touched. Beside it are the reels: they turn as the keys for that side do.
pub const LINE: Rect = Rect::new(48.0, 0.0, 224.0, 58.0);
const FROM: f32 = 54.0;
const TO: f32 = 266.0;
const REEL: (f32, f32) = (27.0, 29.0);
const BODY: (f32, f32) = (6.0, 62.0);
const PRINT: Rgba = Rgba::hex(0xC9CACB);
const INK: Rgba = Rgba::hex(0x24262A);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Play,
    Back,
    On,
    Words,
    Sound,
    Full,
    Deep,
    Sooner,
    Later,
}
pub const KEYS: [Key; 9] =
    [Key::Play, Key::Back, Key::On, Key::Words, Key::Sound, Key::Full, Key::Deep, Key::Sooner, Key::Later];
impl Key {
    fn small(self) -> Option<usize> {
        KEYS[3..].iter().position(|&k| k == self)
    }
    pub fn place(self) -> Rect {
        let around = |x: f32, y: f32, w: f32, h: f32| Rect::new(BODY.0 + x - w / 2.0, BODY.1 + y - h / 2.0, w, h);
        match (self, self.small()) {
            (_, Some(i)) => around(34.0 + 48.0 * i as f32, 101.0, 44.0, 24.0),
            (Key::Play, _) => around(154.0, 43.0, 96.0, 48.0),
            (Key::Back, _) => around(57.0, 43.0, 80.0, 42.0),
            _ => around(251.0, 43.0, 80.0, 42.0),
        }
    }
}
/// Small keys answer a little beside themselves, their names as well.
pub fn hit((x, y): (f32, f32)) -> Option<Key> {
    if y < LINE.h && !LINE.has(x, y) {
        return Some(if x < LINE.x { Key::Back } else { Key::On });
    }
    KEYS.into_iter().find(|k| {
        let r = k.place();
        let (a, b) = if k.small().is_some() { (2.0, 16.0) } else { (6.0, 0.0) };
        Rect::new(r.x - a, r.y - 5.0, r.w + 2.0 * a, r.h + 5.0 + b).has(x, y)
    })
}
/// How much later the words come, in seconds
pub fn late(half: i8, w: &Words) -> String {
    let n = w.tenths(half.unsigned_abs() as u32 * 5);
    format!("{}{n}", ["−", "", "+"][(half.signum() + 1) as usize])
}
pub fn fit(full: bool, w: &Words) -> &'static str {
    if full {
        w.tr("채움", "Fill") // tr: the film fills the whole screen
    } else {
        w.tr("전체", "Fit") // tr: all of the film is to be seen, with black bars
    }
}
/// The pictures for two eyes, as they lie in the file; the key has only room for their letters
pub fn deep(pair: Pair, w: &Words, long: bool) -> &'static str {
    match (pair, long) {
        (Pair::None, _) => w.off,
        // tr: the pictures of the left and the right eye lie side by side in the file; two letters
        (Pair::Side, false) => w.tr("좌|우", "L|R"),
        // tr: the same, the right one first
        (Pair::SideCrossed, false) => w.tr("우|좌", "R|L"),
        // tr: the picture of the left eye on top, the other at the bottom; two letters
        (Pair::Stack, false) => w.tr("상|하", "T|B"),
        // tr: the picture of the left eye at the bottom; two letters
        (Pair::StackCrossed, false) => w.tr("하|상", "B|T"),
        // tr: where the pictures of the left and the right eye lie in the file
        (Pair::Side, _) => w.tr("왼쪽 | 오른쪽", "Left | Right"),
        (Pair::SideCrossed, _) => w.tr("오른쪽 | 왼쪽", "Right | Left"),
        // tr: the picture of the left eye on top, that of the right eye at the bottom
        (Pair::Stack, _) => w.tr("위 | 아래", "Top | Bottom"),
        (Pair::StackCrossed, _) => w.tr("아래 | 위", "Bottom | Top"),
    }
}
/// The place in the film under the pen, 0 to 1
pub fn share(x: f32) -> f32 {
    ((x - FROM) / (TO - FROM)).clamp(0.0, 1.0)
}
/// What stands on the keys
pub struct Panel {
    pub runs: bool,
    /// Milliseconds: the place, and the whole
    pub at: u32,
    pub long: u32,
    pub words: String,
    pub sound: String,
    pub full: bool,
    pub pair: Pair,
    /// Half seconds that the words come later
    pub late: i8,
    pub some_words: bool,
    pub some_sound: bool,
    pub looks: bool,
}
pub fn draw(p: &mut Pen, q: &Panel, feel: impl Fn(Key) -> Feel) {
    kit::mat(p, Side::Bottom);
    line(p, q);
    kit::shadow(p, Rect::new(BODY.0, BODY.1, 308.0, 134.0), 5.0);
    p.l.sprite(&art::REMOTE, BODY.0, BODY.1, Rgba::WHITE, 0.0);
    let one = |p: &mut Pen, k: Key, up: &Sprite, down: &Sprite| {
        let (r, pressed) = (k.place(), feel(k).down);
        p.l.sprite(if pressed { down } else { up }, r.x, r.y, Rgba::WHITE, 0.0);
        r.moved(0.0, pressed as u8 as f32)
    };
    // it says something to the recorder
    let on = KEYS.into_iter().any(|k| feel(k).down);
    p.l.sprite(if on { &art::EYE_ON } else { &art::EYE }, BODY.0 + 146.0, BODY.1, Rgba::WHITE, 0.0);
    let r = one(p, Key::Play, &art::PLAY, &art::PLAY_DOWN);
    let (x, y) = r.middle();
    if q.runs {
        p.l.rect(Rect::new(x - 9.0, y - 9.0, 6.0, 18.0), INK, 0.0);
        p.l.rect(Rect::new(x + 3.0, y - 9.0, 6.0, 18.0), INK, 0.0);
    } else {
        let at = [(x - 7.0, y - 10.0), (x + 10.0, y), (x - 7.0, y + 10.0), (x + 10.0, y)];
        p.l.quad(Tex::NONE, Blend::Alpha, at, [(0.0, 0.0); 4], [INK; 4], [0.0; 4]);
    }
    for (k, s) in [(Key::Back, "−10"), (Key::On, "+10")] {
        let r = one(p, k, &art::SIDE, &art::SIDE_DOWN);
        p.t.label(p.l, Font::Title, r, Align::Middle, INK, s);
    }
    let full = fit(q.full, p.words);
    let keys = [
        (Key::Words, q.words.as_str(), q.some_words),
        (Key::Sound, q.sound.as_str(), q.some_sound),
        (Key::Full, full, true),
        (Key::Deep, deep(q.pair, p.words, false), true),
        (Key::Sooner, "−0.5", q.some_words),
        (Key::Later, "+0.5", q.some_words),
    ];
    for (k, s, on) in keys {
        let r = one(p, k, &art::SMALL, &art::SMALL_DOWN);
        let f = p.t.fitting(Font::Body, 38.0, s);
        // `label` takes a little of the rim
        let s = kit::fitting(p.t, f, s, 41.0);
        p.t.label(p.l, f, r, Align::Middle, if on { INK } else { INK.fade(0.4) }, &s);
    }
    let print = |p: &mut Pen, r: Rect, c: Rgba, s: &str| {
        let f = if p.large && p.t.width(Font::Body, s) as f32 <= r.w { Font::Body } else { Font::Small };
        p.t.label(p.l, f, r, Align::Middle, c, s);
    };
    let under = |k: Key| {
        let r = k.place();
        // the first one is the longest in many languages, and beside it there is room
        let w = if k == Key::Words { 58.0 } else { 48.0 };
        Rect::new(r.x + (r.w - w) / 2.0, r.y + 23.0, w, 12.0)
    };
    for (k, s) in [
        (Key::Words, p.tr("자막", "Subtitles")),
        (Key::Sound, p.tr("소리", "Sound")),
        (Key::Full, p.tr("화면", "Picture")),
        (Key::Deep, p.tr("입체", "3D")),
    ] {
        print(p, under(k), PRINT, s);
    }
    let mut both = under(Key::Sooner);
    both.w = 96.0;
    // tr: {0}: +0.5, by so many seconds the subtitles come later
    let s = p.words.trf("자막 시간 {0}", "Subtitle time {0}", &[&late(q.late, p.words)]);
    print(p, both, if q.some_words { PRINT } else { PRINT.fade(0.45) }, &s);
}
/// The whole film as one piece of tape. What was seen is on the right reel, what is to come on the left one.
fn line(p: &mut Pen, q: &Panel) {
    let share = if q.long == 0 { 0.0 } else { q.at as f32 / q.long as f32 };
    let radius = |share: f32| wound(share) * 23.0 / 56.0;
    let (left, right) = (radius(1.0 - share), radius(share));
    let (a, b) = ((REEL.0, REEL.1 - left + 1.5), (320.0 - REEL.0, REEL.1 - right + 1.5));
    // behind both reels it runs down to where it can be reached
    let low = 19.0;
    let band = |p: &mut Pen, from: (f32, f32), to: (f32, f32), up: Rgba, down: Rgba, high: f32, dy: f32| {
        let (a, b) = ((from.0, from.1 + dy), (to.0, to.1 + dy));
        let at = [a, b, (a.0, a.1 + high), (b.0, b.1 + high)];
        p.l.quad(Tex::NONE, Blend::Alpha, at, [(0.0, 0.0); 4], [up, up, down, down], [0.0; 4]);
    };
    let (g, h) = ((FROM - 6.0, low), (TO + 6.0, low));
    for (from, to) in [(a, g), (g, h), (h, b)] {
        band(p, from, to, Rgba([4, 24, 20, 110]), Rgba([4, 24, 20, 0]), 5.0, 6.0);
        band(p, from, to, Rgba::hex(0x6E5344), Rgba::hex(0x3A2820), 6.0, 0.0);
    }
    for x in [g.0, h.0] {
        // the two pins that lead it
        p.l.rect(Rect::new(x - 2.0, low - 2.0, 4.0, 10.0), Rgba::hex(0x5D6468), 0.0);
        p.l.rect(Rect::new(x - 1.0, low - 2.0, 1.0, 10.0), Rgba::hex(0xDDE3E4), 0.0);
    }
    for (x, r, turn) in [(REEL.0, left, -1.0), (320.0 - REEL.0, right, 1.0)] {
        kit::shadow(p, Rect::new(x - r + 2.0, REEL.1 - r + 2.0, 2.0 * r - 4.0, 2.0 * r - 4.0), 2.0);
        p.l.turned(&art::PACK, x, REEL.1, 0.0, r / 79.0, Rgba::WHITE, 0.0);
        let angle = q.at as f32 / 1000.0 * 0.9 + turn;
        p.l.turned(&art::HUB_SMALL, x, REEL.1, angle, 1.0, Rgba::WHITE, 0.0);
    }
    if q.long > 0 {
        let x = libm::roundf(FROM + share * (TO - FROM));
        p.l.rect(Rect::new(x - 1.0, low - 6.0, 2.0, 17.0), kit::RED, 0.0);
        if q.looks {
            p.l.rect(Rect::new(x - 2.0, low - 7.0, 4.0, 19.0), kit::RED, 0.0);
        }
    }
    let r = Rect::new(FROM, 34.0, TO - FROM, 16.0);
    let pale = Rgba::hex(0xE9F2EC);
    p.t.label(p.l, Font::Bold, r, Align::Left, pale, &clock(q.at / 1000));
    if q.long > 0 {
        p.t.label(p.l, Font::Body, r, Align::Right, pale.fade(0.8), &clock(q.long / 1000));
    }
}
