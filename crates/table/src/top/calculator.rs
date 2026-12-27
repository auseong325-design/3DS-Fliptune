// SPDX-License-Identifier: GPL-3.0-only
//! The calculator with its strip of paper: one piece over both screens, the display above, the keys below.
use super::{
    calendar::DAYS,
    number::{as_written, Sums, Wrong},
    Cx, Shared, Thing,
};
use crate::{
    art::{top as art, top_snd as snd},
    kit::{self, Choice, Did, Keys, Pen, Press, Sheet, Sound, Stock},
    page,
};
use alloc::{string::String, vec, vec::Vec};
use ft_draw::{Align, Blend, Font, Rect, Rgba, Sprite};
use ft_view::{words::Pair, Intent};

/// The keys row by row, as `Sums::key` calls them
const KEYS: &[u8; 24] = b"R789/CP456*BQ123-%N0Z.+=";
const WIDE: usize = 6;
const KEY: (f32, f32) = (43.0, 46.0);
const FROM: (f32, f32) = (31.0, 9.0);
/// The strip of paper: its edges, and where it comes out of the machine
const STRIP: (f32, f32, f32) = (112.0, 176.0, 109.0);
const LINE: f32 = 15.0;
const LCD: [&Sprite; 10] = [
    &art::LCD_0,
    &art::LCD_1,
    &art::LCD_2,
    &art::LCD_3,
    &art::LCD_4,
    &art::LCD_5,
    &art::LCD_6,
    &art::LCD_7,
    &art::LCD_8,
    &art::LCD_9,
];
const GLASS: Rgba = Rgba::hex(0x23291E);

pub struct Calculator {
    sums: Sums,
    press: Press<usize>,
    /// The key that the cross stands on, since it was used
    on: Option<usize>,
    /// Lines of paper that are still inside
    inside: f32,
    /// The strip was torn off and goes: how far
    torn: Option<(f32, Vec<super::number::Line>)>,
    began: bool,
}
impl Default for Calculator {
    fn default() -> Self {
        Calculator { sums: Sums::default(), press: Press::default(), on: None, inside: 0.0, torn: None, began: false }
    }
}
fn at(i: usize) -> Rect {
    Rect::new(FROM.0 + (i % WIDE) as f32 * KEY.0, FROM.1 + (i / WIDE) as f32 * KEY.1, KEY.0, KEY.1)
}
impl Calculator {
    fn key(&mut self, c: &mut Cx, i: usize) {
        c.desk.noise.make_at(c.m, c.i, c.out, Sound::Key, at(i).middle().0, 1.0);
        self.does(c, KEYS[i] as char);
    }
    fn does(&mut self, c: &mut Cx, key: char) {
        let printed = self.sums.printed;
        self.sums.key(key);
        if self.sums.printed != printed {
            self.inside += 2.0;
            c.sound(&snd::PRINT, 160.0, 0.8);
        }
        c.out.push(Intent::Keep(page::CALCULATOR, self.sums.write()));
    }
    fn paper(p: &mut Pen, tape: &[super::number::Line], inside: f32, up: f32) {
        let (x, w, y) = STRIP;
        let y = y - up;
        let high = if tape.is_empty() { 20.0 } else { 14.0 + tape.len() as f32 * 2.0 * LINE };
        let head = libm::roundf(y - high + inside * LINE);
        let from = head.max(-8.0);
        // torn off at the top: teeth
        let (tex, white) = (Stock::White.tex(), Rgba::WHITE);
        kit::shadow(p, Rect::new(x, from, w, (y - from).max(8.0)), 1.0);
        p.l.quad(
            tex,
            Blend::Alpha,
            [(x, from + 3.0), (x + w, from + 3.0), (x, y), (x + w, y)],
            [(0.0, 0.0), (w, 0.0), (0.0, y - from), (w, y - from)],
            [white; 4],
            [0.0; 4],
        );
        if head > -4.0 {
            for i in 0..22 {
                let a = x + i as f32 * 8.0;
                let v = [(a, head + 3.0), (a + 8.0, head + 3.0), (a + 4.0, head), (a + 4.0, head)];
                p.l.quad(
                    tex,
                    Blend::Alpha,
                    [v[2], v[3], v[0], v[1]],
                    [(a - x, 0.0), (a - x, 0.0), (a - x, 3.0), (a - x + 8.0, 3.0)],
                    [white; 4],
                    [0.0; 4],
                );
            }
        }
        p.l.clip(Some(Rect::new(x, 0.0, w, y)));
        let ink = Rgba::hex(0x343C60);
        for (n, l) in tape.iter().rev().enumerate() {
            let top = y - 2.0 - (n + 1) as f32 * 2.0 * LINE + libm::roundf(inside * LINE);
            if top < -2.0 * LINE {
                break;
            }
            let right = |p: &mut Pen, y: f32, c: Rgba, s: &str| {
                let s = &*as_written(s, p.words.tongue);
                // two numbers of twelve digits with their commas are wider than the paper
                let f = if p.t.width(Font::Body, s) as f32 > w - 16.0 { Font::Small } else { Font::Body };
                p.t.draw_in(p.l, f, Rect::new(x + 6.0, y, w - 12.0, LINE), Align::Right, c, s);
            };
            right(p, top, ink, &l.sum);
            match &l.result {
                Some(r) => {
                    let mut s = String::from("= ");
                    s.push_str(r);
                    right(p, top + LINE, ink, &s)
                }
                None => right(p, top + LINE, kit::RED, "= E"),
            }
        }
        p.l.clip(None);
    }
}
impl Thing for Calculator {
    fn step(&mut self, c: &mut Cx) -> bool {
        let mut draw = self.idle(c);
        match self.press.step(&c.hand.finger, |(x, y)| (0..KEYS.len()).find(|&i| at(i).has(x, y))) {
            Did::Down(i) => {
                self.on = None;
                self.key(c, i);
                draw = true;
            }
            Did::Nothing => {}
            _ => draw = true,
        }
        let k = &c.hand.keys;
        let (h, v) = (
            k.again.has(Keys::RIGHT) as i32 - k.again.has(Keys::LEFT) as i32,
            k.again.has(Keys::DOWN) as i32 - k.again.has(Keys::UP) as i32,
        );
        if (h, v) != (0, 0) {
            // it begins at the 5
            self.on = Some(self.on.map_or(8, |i| {
                let (x, y) = (i as i32 % WIDE as i32 + h, i as i32 / WIDE as i32 + v);
                (x.rem_euclid(WIDE as i32) + y.rem_euclid(4) * WIDE as i32) as usize
            }));
            draw = true;
        }
        let by_key = if k.down.has(Keys::X) { Some(23) } else { self.on.filter(|_| k.down.has(Keys::A)) };
        if let Some(i) = by_key {
            self.press.push(i);
            self.key(c, i);
            draw = true;
        }
        if k.down.has(Keys::Y) {
            // tr: the paper of the calculator with the sums on it
            let tear = Choice::new(c.tr("종이 뜯기", "Tear off")).off(self.sums.tape.is_empty());
            let empty = Choice::new(c.tr("메모리 비우기", "Clear memory")).off(self.sums.memory.is_zero());
            c.desk.sheet = Some(Sheet::new(Rect::new(140.0, 60.0, 40.0, 40.0), vec![tear, empty]));
            c.noise(Sound::Clip);
            draw = true;
        }
        draw | self.press.moves(c.m.dt)
    }
    fn picked(&mut self, c: &mut Cx, choice: usize) {
        if choice == 0 {
            self.torn = Some((0.0, core::mem::take(&mut self.sums.tape)));
            c.sound(&snd::TEAR, 160.0, 0.9);
        } else {
            self.sums.memory = Default::default();
        }
        c.out.push(Intent::Keep(page::CALCULATOR, self.sums.write()));
    }
    fn idle(&mut self, c: &mut Cx) -> bool {
        if !core::mem::replace(&mut self.began, true) {
            self.sums = Sums::read(c.m.model.kept(page::CALCULATOR));
        }
        let mut draw = kit::toward(&mut self.inside, 0.0, c.m.dt, 0.07);
        if let Some((t, _)) = &mut self.torn {
            draw = true;
            if !kit::toward(t, 1.0, c.m.dt, 0.3) {
                self.torn = None;
            }
        }
        draw
    }
    fn top(&mut self, p: &mut Pen, _: &Shared) {
        p.l.sprite(&art::CALC_TOP, 59.0, 88.0, Rgba::WHITE, 0.0);
        Calculator::paper(p, &self.sums.tape, self.inside, 0.0);
        if let Some((t, tape)) = &self.torn {
            Calculator::paper(p, tape, 0.0, t * t * 240.0);
        }
        let shown = self.sums.text().unwrap_or("E".into());
        let whole = shown.find('.').unwrap_or(shown.len());
        // from the right: twelve digits and a sign, the point and the commas in the gaps behind them. Where a comma stands
        // before the tenths, the thousands have a tick at the top, as such machines have it there.
        let comma = p.words.tongue.tenths == ',';
        let place = |cell: usize| 292.0 - cell as f32 * 17.0;
        (0..13).for_each(|i| p.l.sprite(&art::LCD_8, place(i), 165.0, GLASS.fade(0.055), 0.0));
        let mut cell = 0;
        for (i, b) in shown.bytes().enumerate().rev() {
            let x = place(cell);
            let s = match b {
                b'0'..=b'9' => LCD[(b - b'0') as usize],
                b'-' => &art::LCD_MINUS,
                b'E' => &art::LCD_E,
                _ => continue,
            };
            p.l.sprite(s, x, 165.0, GLASS.fade(0.88), 0.0);
            let left = whole.saturating_sub(i + 1);
            if shown.as_bytes().get(i + 1) == Some(&b'.') {
                p.l.rect(Rect::new(x + 13.0, 187.0, 3.0, 3.0), GLASS.fade(0.88), 0.0);
                if comma {
                    p.l.rect(Rect::new(x + 12.0, 190.0, 3.0, 2.0), GLASS.fade(0.88), 0.0);
                }
            } else if i < whole && left > 0 && left % 3 == 0 && b != b'-' {
                if comma {
                    p.l.rect(Rect::new(x + 14.0, 165.0, 2.0, 4.0), GLASS.fade(0.88), 0.0);
                    cell += 1;
                    continue;
                }
                p.l.rect(Rect::new(x + 13.0, 187.0, 2.0, 3.0), GLASS.fade(0.88), 0.0);
                p.l.rect(Rect::new(x + 12.0, 190.0, 2.0, 2.0), GLASS.fade(0.88), 0.0);
            }
            cell += 1;
        }
        let mut small = |x: f32, s: &str| p.t.draw(p.l, Font::Small, x, 154.0, GLASS.fade(0.85), s);
        if !self.sums.memory.is_zero() {
            small(91.0, "M");
        }
        if let Some(op) = self.sums.op {
            small(
                103.0,
                match op {
                    '*' => "×",
                    '/' => "÷",
                    '+' => "+",
                    _ => "-",
                },
            );
        }
        let why = self.sums.wrong.map(|w| match w {
            Wrong::Zero => Pair("0으로 나눌 수 없음", "Can't divide by 0"),
            Wrong::Long => Pair("12자리 초과", "Over 12 digits"),
        });
        if let Some(why) = why {
            let s = p.say(why);
            p.t.draw(p.l, Font::Small, 120.0, 154.0, GLASS.fade(0.85), s);
        }
    }
    fn bottom(&mut self, p: &mut Pen, _: &Shared) {
        p.l.sprite(&art::CALC, 19.0, 0.0, Rgba::WHITE, 0.0);
        for (i, &key) in KEYS.iter().enumerate() {
            let (r, down) = (at(i), self.press.feel(i).down);
            let s = match (key, down) {
                (b'0'..=b'9' | b'.' | b'Z', false) => &art::KEY_WHITE,
                (b'0'..=b'9' | b'.' | b'Z', true) => &art::KEY_WHITE_DOWN,
                (b'C', false) => &art::KEY_RED,
                (b'C', true) => &art::KEY_RED_DOWN,
                (_, false) => &art::KEY_GREY,
                _ => &art::KEY_GREY_DOWN,
            };
            p.l.sprite(s, r.x + 1.0, r.y + 2.0, Rgba::WHITE, 0.0);
        }
        for (i, &key) in KEYS.iter().enumerate() {
            let r = at(i).moved(0.0, self.press.feel(i).down as u8 as f32);
            let ink = if matches!(key, b'0'..=b'9' | b'.' | b'Z') { kit::INK } else { Rgba::hex(0xF5F1E8) };
            if key == b'B' {
                rubout(p, r.middle(), ink);
                continue;
            }
            let (x, y) = r.middle();
            let mut print = |s: &Sprite, dx: f32| {
                p.l.sprite(s, libm::roundf(x + dx - s.w as f32 / 2.0), libm::roundf(y - s.h as f32 / 2.0), ink, 0.0)
            };
            let s = match key {
                b'0'..=b'9' => DAYS[(key - b'0') as usize],
                b'Z' => {
                    print(DAYS[0], -6.0);
                    print(DAYS[0], 6.0);
                    continue;
                }
                b'.' => {
                    p.l.rect(Rect::new(x - 1.5, y + 4.0, 4.0, 4.0), ink, 0.0);
                    if p.words.tongue.tenths == ',' {
                        p.l.rect(Rect::new(x - 1.5, y + 8.0, 2.0, 3.0), ink, 0.0);
                    }
                    continue;
                }
                b'/' => &art::ON_DIVIDE,
                b'*' => &art::ON_TIMES,
                b'-' => &art::ON_LESS,
                b'+' => &art::ON_PLUS,
                b'=' => &art::ON_EQUALS,
                b'%' => &art::ON_PERCENT,
                b'C' => &art::ON_CLEAR,
                b'R' => &art::ON_MR,
                b'P' => &art::ON_M_PLUS,
                b'Q' => &art::ON_M_LESS,
                _ => &art::ON_SIGN,
            };
            print(s, 0.0);
        }
        if let Some(i) = self.on {
            let r = at(i).inset(8.0);
            let c = if at(i) == at(5) || matches!(KEYS[i], b'0'..=b'9' | b'.' | b'Z') {
                kit::PENCIL
            } else {
                Rgba::hex(0xF5F1E8)
            };
            kit::circle_with(p, r, i as u32, 1.0, c);
        }
    }
    fn edge(&self, p: &mut Pen) {
        p.l.sprite(&art::CALC, 19.0, 0.0, Rgba::WHITE, 0.0);
    }
}
/// One digit back: an arrow with a cross in it, as it is printed on such keys
fn rubout(p: &mut Pen, (x, y): (f32, f32), c: Rgba) {
    let line = |p: &mut Pen, a: (f32, f32), b: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let k = 0.75 / libm::hypotf(dx, dy).max(0.1);
        let (nx, ny) = (-dy * k, dx * k);
        let at = [(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (a.0 - nx, a.1 - ny), (b.0 - nx, b.1 - ny)];
        p.l.card(ft_draw::Tex::NONE, at.map(|q| (q.0 + x, q.1 + y)), [(0.0, 0.0); 4], c, [0.0; 4]);
    };
    for (a, b) in [
        ((-9.0, 0.0), (-4.0, -5.0)),
        ((-4.0, -5.0), (9.0, -5.0)),
        ((9.0, -5.0), (9.0, 5.0)),
        ((9.0, 5.0), (-4.0, 5.0)),
        ((-4.0, 5.0), (-9.0, 0.0)),
        ((0.0, -2.5), (5.0, 2.5)),
        ((5.0, -2.5), (0.0, 2.5)),
    ] {
        line(p, a, b);
    }
}
