// SPDX-License-Identifier: MIT
//! The folded insert, record and transport. All page text is set with the
//! same glyphs and language tables as the player, including bidirectional text.
use super::{street, Pose, Room, TURNS};
use crate::{art::encore as art, build::short, scene::Moment, screens::Screens, words::Words};
use ft_draw::{Align, Blend, Font, List, Nine, Rect, Rgba, Sprite, Tex, Type};

fn page(n: usize, w: &Words) -> [&'static str; 3] {
    match n {
        0 => [w.tr("만든 이", "Created by"), "auseong325-design", concat!("3DS Fliptune  ", env!("CARGO_PKG_VERSION"))],
        1 => [w.tr("곡명", "Title"), w.tr("불이 꺼진 뒤에도", "A Light Left On"), "6/8  ·  1:31"],
        2 => [w.tr("시스템", "System"), "devkitPro  ·  Rust", "libctru  ·  citro3d"],
        3 => [w.tr("소리", "Sound"), "FFmpeg  ·  APE  ·  Opus", "OpenDSP  ·  Tremor  ·  libogg"],
        4 => ["HivelyTracker", "Pete Gordon", "AHX  ·  HVL"],
        5 => ["Game_Music_Emu", "Shay Green", "SAP  ·  ymfm  ·  jsSID"],
        6 => ["Fliptune  ·  libxmp", "MDX  ·  S98  ·  XMI", "MuseScore_General"],
        7 => ["Fliptune", "IDSP  ·  HPS  ·  KTSS", "vgmstream  ·  docs"],
        8 => [w.tr("동영상", "Video"), "FFmpeg  ·  Wuffs", "libvpx  ·  OpenJPEG"],
        9 => [w.tr("글꼴", "Fonts"), "Galmuri  ·  Lee Minseo", "Noto  ·  Fusion Pixel"],
        10 => [w.tr("소리", "Sound"), "Mechvibes", "Hai Nguyen  ·  CC BY 4.0"],
        11 => [w.tr("언어", "Language"), "58  ·  Unicode", "Azahar  ·  QEMU"],
        12 => ["T3 Code", "Claude  ·  Opus 5.6", "Codex  ·  GPT-6.3 Astra"],
        _ => [
            "3DS Fliptune",
            w.tr("들어 주셔서 감사합니다.", "Thank you for listening."),
            w.tr("앞으로도 계속 들어주세요:)", "Keep listening :)"),
        ],
    }
}

fn center(t: &mut Type, l: &mut List, at: (f32, f32, f32), font: Font, c: Rgba, s: &str) {
    let (x, y, width) = at;
    let f = t.fitting(font, width, s);
    let line = |l: &mut List, t: &mut Type, y: f32, s: &str| {
        t.draw_in(l, f, Rect::new(x, y, width, 16.), Align::Middle, c, s);
    };
    if t.width(f, s) <= width as i32 {
        line(l, t, y, s);
        return;
    }
    // Use a second line for long translations. Prefer a word break.
    let mut split = None;
    let mut best = i32::MAX;
    for (i, ch) in s.char_indices().skip(1) {
        let (a, b) = s.split_at(i);
        let left = t.width(f, a.trim_end());
        let right = t.width(f, b.trim_start());
        let widest = left.max(right);
        let score = (left - right).abs() + if ch.is_whitespace() { 0 } else { 160 };
        if widest <= width as i32 && score < best {
            best = score;
            split = Some((a.trim_end(), b.trim_start()));
        }
    }
    if let Some((a, b)) = split {
        line(l, t, y - 6., a);
        line(l, t, y + 6., b);
    } else {
        #[cfg(test)]
        panic!("credit text needs a third line ({width}): {s}");
        #[cfg(not(test))]
        line(l, t, y, s);
    }
}

// The deck does not inherit the insert's slide. Both the bearing and the
// crook of the tonearm pivot around fixed screen coordinates.
const BED_X: f32 = 191.;
const BED_Y: f32 = 9.;
pub(super) const DECK_LEFT: f32 = BED_X + 2.;
const SPINDLE: (f32, f32) = (BED_X + 61., BED_Y + 84.);
const PIVOT: (f32, f32) = (BED_X + 111., BED_Y + 39.);
const RECORD: Sprite = Sprite { tex: art::VINYL, x: 0, y: 0, w: 108, h: 108, scale: 1 };
const ARM: Sprite = Sprite { tex: art::VINYL, x: 108, y: 0, w: 20, h: 100, scale: 1 };

fn arm_angle(open: f32, ms: u32) -> f32 {
    // 68 pixels between pivot and stylus. The stylus travels from the
    // outside of the LP (48 px) to the runout (24 px), never across the label.
    -0.112 + open * (0.225 + 0.372 * (ms.min(super::LAST) as f32 / super::LAST as f32))
}

fn deck(l: &mut List, t: &mut Type, r: &Room, p: Pose, c: super::Credits, ms: u32) {
    let (x, y) = (BED_X, BED_Y);
    let case = Sprite { tex: art::DECK, x: 2, y: 2, w: 124, h: 126, scale: 1 };
    let foot = Sprite { tex: art::DECK_FOOT, x: 2, y: 0, w: 124, h: 62, scale: 1 };
    let shadow =
        Nine { sprite: Sprite { tex: art::VINYL, x: 1, y: 109, w: 18, h: 18, scale: 1 }, edge: [8; 4], repeat: false };
    l.nine(&shadow, Rect::new(x + 1., y + 2., 128., 192.), Rgba::BLACK.fade(0.44), 0.);
    l.sprite(&case, x + 2., y + 2., Rgba::WHITE, 0.);
    l.sprite(&foot, x + 2., y + 128., Rgba::WHITE, 0.);

    // Only the vinyl and its print rotate. The grooves' broad reflection,
    // the spindle and the lamp stay still under the light of the room.
    let (cx, cy) = SPINDLE;
    l.turned(&RECORD, cx, cy, r.platter_angle(), 1., Rgba::WHITE, 0.);
    l.rect(Rect::new(cx - 2., cy - 1., 4., 3.), Rgba::hex(0x352829), 0.);
    l.rect(Rect::new(cx - 1., cy - 2., 2., 4.), Rgba::hex(0xd7a65e), 0.);
    l.rect(Rect::new(cx - 1., cy - 1., 2., 1.), Rgba::hex(0xfff6bd), 0.);

    // Rotate the 100 px strip around y = 21, not around its midpoint.
    let angle = arm_angle(p.open, ms);
    let (sin, cos) = ft_draw::mat::sin_cos(angle);
    let (ax, ay) = (PIVOT.0 - 29. * sin, PIVOT.1 + 29. * cos);
    l.turned(&ARM, ax + 1., ay + 2., angle, 1., Rgba::BLACK.fade(0.63), 0.);
    l.turned(&ARM, ax, ay, angle, 1., Rgba::WHITE, 0.);

    let amber = Rgba::hex(0xffbe60);
    let ivory = Rgba::hex(0xffeec1);
    if r.motor(c) {
        let lamp = Sprite { tex: art::HALO, x: 0, y: 0, w: 64, h: 64, scale: 1 };
        l.stretch(&lamp, Rect::new(x + 90., y + 10., 14., 14.), amber, 0.);
        l.rect(Rect::new(x + 96., y + 16., 2., 2.), Rgba::hex(0xfff6bc), 0.);
    }
    let side = ["A", "B", "C", "D", "E", "F"][c.playing.unwrap_or(0).min(5) as usize];
    center(t, l, (x + 17., y + 12., 22.), Font::Body, if c.unlocked { amber } else { ivory }, side);
    let sec = if ms >= super::LAST { 91 } else { ms / 1000 };
    let clock = short(format_args!("{}:{:02} / 1:31", sec / 60, sec % 60));
    center(t, l, (x + 17., y + 147., 94.), Font::Small, ivory, &clock);
    let fill = libm::roundf(80. * ms as f32 / super::LAST as f32);
    l.rect(Rect::new(x + 24., y + 164., fill, 2.), amber, 0.);
    l.rect(Rect::new(x + 23. + fill, y + 162., 3., 5.), ivory, 0.);
}

pub(super) fn draw(l: &mut List, t: &mut Type, w: &Moment, r: &Room, p: Pose, ms: u32, words: &Words) {
    let m = w.model;
    let c = m.credits();
    let large = Screens::large(m);
    let normal = if large { Font::Title } else { Font::Body };
    l.clear(Rgba::hex(0x2c1b1a));
    let wood = Sprite { tex: art::DESK, x: 4, y: 4, w: 120, h: 55, scale: 1 };
    l.stretch(&wood, Rect::new(0., 0., 320., 206.), Rgba::hex(0xebc8bd), 0.);
    for n in 0..5 {
        l.rect(Rect::new(0., n as f32 * 43. + 17., 320., 1.), Rgba::BLACK.fade(0.23), 0.);
    }
    deck(l, t, r, p, c, ms);
    let (warm, cream, umber) = (Rgba::hex(0xe9ae60), Rgba::hex(0xffefbf), Rgba::hex(0x402623));
    let x = 5. - libm::roundf(p.slide * 194.);
    let y = 12.;
    let red = Rgba::hex(0xa53924);
    let ink = Rgba::hex(0x112d33);
    l.rect(Rect::new(x - 1., y + 4., 187., 183.), Rgba::BLACK.fade(0.42), 0.);
    l.rect(Rect::new(x, y, 184., 184.), Rgba::hex(0xb3936b), 0.);
    l.shade(Rect::new(x, y, 182., 182.), Rgba::hex(0xfff2d3), Rgba::hex(0xf1d9ae), 0.);
    l.rect(Rect::new(x + 4., y + 4., 174., 174.), Rgba::hex(0xf8eacb), 0.);
    l.rect(Rect::new(x + 8., y + 6., 1., 170.), Rgba::hex(0xe6ceaa), 0.);
    center(t, l, (x + 10., y + 7., 162.), Font::Body, ink, words.tr("크레딧 룸", "Credits Room"));
    let page_number = short(format_args!("{} / {}", r.page + 1, TURNS.len()));
    center(t, l, (x + 127., y + 20., 45.), Font::Small, ink, &page_number);
    for n in 0..TURNS.len() {
        let x = x + 14. + 8. * n as f32;
        let dot = if r.page == n {
            red
        } else if r.manual.is_some() {
            Rgba::hex(0xb7a992)
        } else {
            Rgba::hex(0xb09266)
        };
        let b = if r.page == n { 3. } else { 2. };
        let y = y + 26.;
        l.quad(
            Tex::NONE,
            Blend::Alpha,
            [(x, y - b), (x + b, y), (x - b, y), (x, y + b)],
            [(0., 0.); 4],
            [dot; 4],
            [0.; 4],
        );
    }
    let [topic, title, by] = page(r.page, words);
    let offset = r.turn as f32 / 220.;
    let px = x + 10. + libm::roundf(3. * offset);
    center(t, l, (px, y + 39., 162.), normal, red, topic);
    center(t, l, (px, y + 65., 162.), Font::Title, ink, title);
    center(t, l, (px, y + 95., 162.), normal, Rgba::hex(0x544036), by);
    if r.turn > 0 {
        l.rect(Rect::new(x + 10., y + 32., 162., 86.), Rgba::hex(0xf8eacb).fade(0.7 * offset), 0.);
    }
    let road = if w.still() && !c.finished { 0 } else { ms };
    street::draw(l, x + 10., y + 122., road, p.night.clamp(0., 1.));
    let keys_y = libm::roundf(p.slide * 34.);
    let mut y = 206. + keys_y;
    l.shade(Rect::new(0., y, 320., 34.), Rgba::hex(0x3b251f), Rgba::hex(0x221618), 0.);
    l.rect(Rect::new(0., y, 320., 1.), warm.fade(0.57), 0.);
    y += 9.;
    let play = if c.finished {
        words.tr("다시", "Again")
    } else if c.paused || c.opening {
        words.play
    } else {
        words.tr("멈춤", "Pause")
    };
    for (pos, width, key, label) in [
        (0., 102., "B", words.tr("돌아가기", "Back")),
        (102., 103., "A", play),
        (205., 115., "Y", words.tr("처음부터", "From the start")),
    ] {
        let key_x = pos + 5.;
        l.rect(Rect::new(key_x, y, 17., 16.), cream, 0.);
        center(t, l, (key_x, y + 1., 17.), Font::Body, umber, key);
        center(t, l, (key_x + 19., y + 1., width - 27.), normal, cream, label);
    }
}
