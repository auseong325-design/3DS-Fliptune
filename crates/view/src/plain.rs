// SPDX-License-Identifier: MIT
//! A theme without any pictures: for tests, and in place of a theme that is not there yet. Every thing is a flat field with
//! its name in it. In tests it writes down what it was asked to draw.
use crate::{
    art,
    model::{Now, Row, Status},
    scene::{crates::Dress, Moment, Scene},
    skin::{at, Feel, KeyKind, Page, Pen, Places, Push, Sign, Theme, Touch, Way},
    words,
};
use core::ops::Range;
use ft_draw::{Align, Font, List, Nine, Rect, Rgba, Sprite, Tex, Type};

const INK: Rgba = Rgba::hex(0x2B2B30);
const NOTE: Rgba = Rgba::hex(0x74747E);
const FAINT: Rgba = Rgba::hex(0xA8A8B0);
const PAPER: Rgba = Rgba::hex(0xF1F1EE);
const DESK: Rgba = Rgba::hex(0xD5D6D8);
const FIELD: Rgba = Rgba::hex(0xE2E3E4);
const DOWN: Rgba = Rgba::hex(0xC2C5CA);
const ON: Rgba = Rgba::hex(0xF4D9B8);

const fn page(x: u16, w: u16, h: u16) -> Sprite {
    Sprite { tex: Tex::asset(art::DEMO, 26), x, y: 0, w, h, scale: 1 }
}
const PLACES: Places = Places {
    rows: [Rect::new(9.0, 54.0, 298.0, 144.0), Rect::new(9.0, 54.0, 298.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 2.0, 52.0, 20.0), Rect::new(232.0, 3.0, 62.0, 23.0)],
    letters: Rect::new(294.0, 54.0, 17.0, 144.0),
    all: Rect::new(214.0, 31.0, 46.0, 20.0),
    mix: Rect::new(264.0, 31.0, 46.0, 20.0),
};
const DRESS: Dress = Dress {
    room: Sprite { tex: Tex::asset(art::DEMO, 24), x: 0, y: 0, w: 412, h: 240, scale: 1 },
    room_z: 11.0,
    ground: 120.0,
    crate_mesh: Tex::asset(art::DEMO, 27),
    crate_tex: Tex::asset(art::DEMO, 25),
    crate_glass: false,
    edge: Rgba::hex(0xE6DCC4),
    shadow: page(128, 64, 64),
    label: Nine { sprite: page(0, 64, 56), edge: [8, 8, 10, 10], repeat: false },
    tag: Nine { sprite: page(72, 24, 24), edge: [6, 6, 8, 8], repeat: false },
    ink: INK,
    note: NOTE,
    rule: FAINT,
};
pub struct Plain {
    scene: Still,
    group: u16,
    way: Way,
}
impl Plain {
    /// For tests of what only some themes have
    #[cfg(test)]
    pub fn with(way: Way) -> Plain {
        Plain { way, ..Plain::default() }
    }
    /// It waits for this group.
    pub fn of(group: u16) -> Plain {
        Plain { scene: Still, group, way: Way::Plain }
    }
}
impl Default for Plain {
    fn default() -> Self {
        Plain::of(art::UI)
    }
}
/// Cover, title and artist, no movement
struct Still;
impl Scene for Still {
    fn group(&self) -> u16 {
        art::UI
    }
    fn step(&mut self, _: &Moment) -> bool {
        false
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        l.rect(Rect::new(0.0, 0.0, 400.0, 240.0), DESK, 0.0);
        let r = Rect::new(136.0, 34.0, 128.0, 128.0);
        l.rect(r, FAINT, 0.0);
        if now.cover {
            let (a, b) = ((r.x, r.y), (r.x + r.w, r.y + r.h));
            let corners = [a, (b.0, a.1), (a.0, b.1), b];
            l.card(
                Tex::COVER,
                corners,
                [(0.0, 0.0), (256.0, 0.0), (0.0, 256.0), (256.0, 256.0)],
                Rgba::WHITE,
                [0.0; 4],
            );
        }
        let line = |y: f32| Rect::new(20.0, y, 360.0, 20.0);
        t.draw_in(l, Font::Title, line(172.0), Align::Middle, INK, now.title);
        t.draw_in(l, Font::Body, line(194.0), Align::Middle, NOTE, now.artist);
    }
}
#[cfg(test)]
std::thread_local! {
    pub static SEEN: std::cell::RefCell<Vec<(&'static str, String, Rect, Feel)>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// Tests see what was drawn.
fn note(_what: &'static str, _text: &str, _at: Rect, _f: Feel) {
    #[cfg(test)]
    SEEN.with(|s| s.borrow_mut().push((_what, _text.into(), _at, _f)));
}
/// A field with a text in the middle or at its left
fn show(p: &mut Pen, what: &'static str, at: Rect, a: Align, text: &str, f: Feel) {
    note(what, text, at, f);
    let field = match f {
        Feel { down: true, .. } => DOWN,
        Feel { on: true, .. } => ON,
        Feel { chosen: true, .. } => FIELD.mix(ON, 0.4 * f.t),
        _ => FIELD,
    };
    p.list.rect(at.inset(1.0), field, 0.0);
    let ink = if f.off { FAINT } else { INK };
    let font = p.font();
    p.text(font, Rect::new(at.x + 6.0, at.y, at.w - 12.0, at.h), a, ink, text);
}

#[allow(clippy::too_many_arguments)]
impl Theme for Plain {
    fn name(&self) -> [&'static str; 2] {
        ["없음", "None"]
    }
    fn group(&self) -> u16 {
        self.group
    }
    fn tile(&mut self, p: &mut Pen, _: Rect, at: Rect, name: &str, feel: Feel) {
        self.choice(p, at, name, feel);
    }
    fn way(&self) -> Way {
        self.way
    }
    fn wheel(&mut self, p: &mut Pen, (x, y): (f32, f32), radius: f32, hub: f32, _: f32, feel: [Feel; 5]) {
        let side = 34.0;
        let far = (radius + hub) / 2.0;
        let places = [(0.0, -far), (far, 0.0), (0.0, far), (-far, 0.0), (0.0, 0.0)];
        for ((name, (dx, dy)), f) in ["MENU", ">>", ">", "<<", "o"].into_iter().zip(places).zip(feel) {
            show(p, "ring", Rect::new(x + dx - side / 2.0, y + dy - side / 2.0, side, side), Align::Middle, name, f);
        }
    }
    fn wheel_list(
        &mut self,
        p: &mut Pen,
        title: &str,
        rows: &[Row],
        first: u32,
        _: u32,
        chosen: u32,
        (letter, t): (&str, f32),
    ) {
        p.list.rect(Rect::new(0.0, 0.0, 400.0, 240.0), DESK, 0.0);
        show(p, "over", Rect::new(20.0, 24.0, 360.0, 20.0), Align::Middle, title, Feel::default());
        for (i, row) in rows.iter().enumerate() {
            let feel = Feel { chosen: chosen == first + i as u32, on: row.playing, t: 1.0, ..Feel::default() };
            show(p, "way", Rect::new(20.0, 46.0 + 24.0 * i as f32, 360.0, 24.0), Align::Left, row.name, feel);
        }
        if t > 0.0 {
            show(p, "large", Rect::new(180.0, 100.0, 40.0, 40.0), Align::Middle, letter, Feel { t, ..Feel::default() });
        }
    }
    fn places(&self) -> &Places {
        &PLACES
    }
    fn scene(&mut self) -> &mut dyn Scene {
        &mut self.scene
    }
    fn dress(&self) -> &Dress {
        &DRESS
    }
    fn ground(&mut self, p: &mut Pen, page: Page) {
        show(p, "ground", Rect::default(), Align::Left, "", Feel::default());
        let _ = page;
        p.list.rect(Rect::new(0.0, 0.0, 320.0, 240.0), DESK, 0.0);
        p.list.rect(at::PAPER, PAPER, 0.0);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], _: usize, feel: [Feel; 5]) {
        (0..5).for_each(|i| show(p, "tab", at::TABS[i], Align::Middle, names[i], feel[i]));
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        show(p, "star", Rect::new(14.0, 34.0, 26.0, 22.0), Align::Middle, "*", star);
        show(p, "title", Rect::new(44.0, 34.0, 180.0, 22.0), Align::Left, now.title, Feel::default());
        let k = grab.unwrap_or(now.ms as f32 / now.len_ms.max(1) as f32);
        let ms = grab.map_or(now.ms, |g| (g * now.len_ms as f32) as u32);
        let time = alloc::format!("{} / {}", &*words::time(ms), &*words::time(now.len_ms));
        show(p, "time", Rect::new(226.0, 34.0, 80.0, 22.0), Align::Right, &time, Feel::default());
        p.list.rect(at::LINE, FAINT, 0.0);
        p.list.rect(Rect { w: at::LINE.w * k, ..at::LINE }, INK, 0.0);
    }
    fn transport(&mut self, p: &mut Pen, middle: Sign, feel: [Feel; 3]) {
        let names = ["<<", if middle == Sign::Play { ">" } else { "||" }, ">>"];
        for (i, (x, y, r)) in at::BIG.into_iter().enumerate() {
            show(p, "big", Rect::new(x - r, y - r, 2.0 * r, 2.0 * r), Align::Middle, names[i], feel[i]);
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, name: &str, value: Option<&str>, feel: Feel) {
        match value {
            Some(v) => show(p, "small", at, Align::Middle, &alloc::format!("{name} {v}"), feel),
            None => show(p, "small", at, Align::Middle, name, feel),
        }
    }
    fn head(&mut self, p: &mut Pen, name: &str, note: &str, buttons: Option<[Feel; 2]>) {
        show(p, "head", Rect::new(10.0, 31.0, 130.0, 20.0), Align::Left, name, Feel::default());
        let end = p.end.unwrap_or(212.0);
        p.text(Font::Small, Rect::new(142.0, 31.0, (end - 142.0).max(0.0), 20.0), Align::Left, NOTE, note);
        if let Some([all, mix]) = buttons {
            show(p, "all", PLACES.all, Align::Middle, p.words.all, all);
            show(p, "mix", PLACES.mix, Align::Middle, p.words.mix, mix);
        }
    }
    fn row(&mut self, p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
        show(p, "row", at, Align::Left, row.name, feel);
        if let Some(n) = p.number().filter(|_| self.way == Way::Jukebox) {
            let n = core::str::from_utf8(&n).unwrap_or_default();
            show(p, "number", Rect { w: at::NUMBER, ..at }, Align::Left, n, feel);
        }
        if let Some(b) = push {
            show(p, "push", b.at, Align::Middle, if b.feel.on { p.words.pushed } else { p.words.push }, b.feel);
        } else if row.ms > 0 {
            p.text(Font::Small, Rect { w: at.w - 40.0, ..at }, Align::Right, NOTE, &words::time(row.ms));
        }
    }
    fn letters(&mut self, p: &mut Pen, letters: &[&str], now: Option<usize>, _: Feel) {
        let step = PLACES.letters.h / letters.len().max(1) as f32;
        for (i, s) in letters.iter().enumerate() {
            let r = Rect::new(PLACES.letters.x, PLACES.letters.y + i as f32 * step, PLACES.letters.w, step);
            p.letters.label(p.list, Font::Small, r, Align::Middle, if now == Some(i) { INK } else { FAINT }, s);
            note("letter", s, r, Feel { chosen: now == Some(i), ..Feel::default() });
        }
    }
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32) {
        let at = Rect::new(250.0, (y - 18.0).clamp(30.0, 160.0), 36.0, 36.0);
        show(p, "bubble", at, Align::Middle, letter, Feel { t, ..Feel::default() });
    }
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str) {
        show(p, "empty", Rect::new(20.0, 96.0, 280.0, 24.0), Align::Middle, text, Feel::default());
        p.text(Font::Small, Rect::new(12.0, 124.0, 296.0, 16.0), Align::Middle, NOTE, note);
    }
    fn bare(&mut self, p: &mut Pen, at: Rect, text: &str, note: &str) {
        show(p, "empty", Rect { y: at.y + 24.0, h: 24.0, ..at }, Align::Middle, text, Feel::default());
        p.text(Font::Small, Rect { y: at.y + 52.0, h: 16.0, ..at }, Align::Middle, NOTE, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        let bar = Feel { down: feel.chosen, ..Feel::default() };
        show(p, "mini", Rect { w: 249.0, ..at::MINI }, Align::Left, now.title, bar);
        let (x, y) = at::MINI_BUTTON;
        let sign = if feel.on { "||" } else { ">" };
        show(p, "button", Rect::new(x - 14.0, y - 13.0, 28.0, 26.0), Align::Middle, sign, feel);
    }
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        show(p, "line", at, Align::Left, text, feel);
    }
    fn key(&mut self, p: &mut Pen, at: Rect, name: &str, kind: KeyKind, feel: Feel) {
        show(p, "key", at, Align::Middle, if kind == KeyKind::Back { "<" } else { name }, feel);
    }
    fn typed(&mut self, p: &mut Pen, text: &str, _: bool, _: bool) {
        show(p, "typed", at::TYPED, Align::Left, text, Feel::default());
    }
    fn answers(&mut self, p: &mut Pen, rows: &[(Row, Option<Range<usize>>)], first: u32, total: u32, c: Option<u32>) {
        let all = Rect::new(0.0, 0.0, 400.0, 240.0);
        p.list.rect(all, DESK, 0.0);
        let text = if total == 0 { p.words.no_answer.into() } else { p.words.answers(p.m.model.found()) };
        show(p, "found", Rect::new(20.0, 22.0, 360.0, 22.0), Align::Left, &text, Feel::default());
        for (i, (row, _)) in rows.iter().enumerate() {
            let feel = Feel { chosen: c == Some(first + i as u32), t: 1.0, ..Feel::default() };
            show(p, "answer", Rect::new(20.0, 50.0 + 28.0 * i as f32, 360.0, 28.0), Align::Left, row.name, feel);
        }
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        show(p, "sheet", at, Align::Left, "", Feel::default());
        let r = crate::kit::unfold(at, from, t);
        p.list.rect(r.inset(-2.0), NOTE, 0.0);
        p.list.rect(r, PAPER, 0.0);
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, name: &str, feel: Feel) {
        show(p, "choice", at, Align::Left, name, feel);
    }
    fn setting(&mut self, p: &mut Pen, at: Rect, name: &str, values: &[&str], now: usize, feel: &[Feel]) {
        let _ = now;
        p.text(Font::Body, Rect::new(at.x + 6.0, at.y, 150.0, at.h), Align::Left, INK, name);
        let cells = crate::kit::cells(p.letters, p.large, at, values);
        (0..values.len()).for_each(|i| show(p, "value", cells[i], Align::Middle, values[i], feel[i]));
    }
    fn fact(&mut self, p: &mut Pen, at: Rect, name: &str, value: &str) {
        p.text(Font::Body, Rect::new(at.x + 6.0, at.y, 80.0, at.h), Align::Left, NOTE, name);
        show(p, "fact", Rect::new(at.x + 88.0, at.y, at.w - 88.0, at.h), Align::Left, value, Feel::default());
    }
    fn note(&mut self, p: &mut Pen, text: &str, t: f32) {
        show(
            p,
            "note",
            Rect::new(7.0, 203.0 - 22.0 * t, 306.0, 22.0),
            Align::Left,
            text,
            Feel { t, ..Feel::default() },
        );
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        show(p, "clock", Rect::new(6.0, 3.0, 40.0, 16.0), Align::Left, &words::clock(&s.date), Feel::default());
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        for (i, s) in lines.into_iter().enumerate() {
            let feel = Feel { on: i == 1, t, ..Feel::default() };
            show(p, "sung", Rect::new(20.0, 150.0 + 26.0 * i as f32, 360.0, 26.0), Align::Middle, s, feel);
        }
    }
    fn sound(&self, s: Touch) -> Option<u16> {
        Some(Tex::asset(art::UI, s as u16).0)
    }
}
