// SPDX-License-Identifier: GPL-3.0-only
//! The stopwatch above, its two buttons on the strap below. Every lap is printed on a slip.
use super::{cut, Cx, Shared, Thing};
use crate::{
    art::{top as pic, top_snd as snd},
    kit::{self, Choice, Did, Keys, Pen, Press, Ruling, Sheet, Sound, Stock},
    page,
};
use alloc::{format, string::String, vec, vec::Vec};
use ft_base::{Rd, Wr};
use ft_draw::{Align, Font, Rect, Rgba, Sprite};
use ft_view::Intent;

const MOST: usize = 50;
/// The dial's middle, that of the small one, and the window
const DIAL: (f32, f32) = (116.0, 134.0);
/// Lap and reset at the left, start and stop at the right
const BUTTONS: [(f32, f32); 2] = [(96.0, 84.0), (224.0, 84.0)];
const SLIP: Rect = Rect::new(238.0, 14.0, 138.0, 212.0);
const LINE: f32 = 17.0;
const DIGITS: [&Sprite; 10] = [
    &pic::SMALL_0,
    &pic::SMALL_1,
    &pic::SMALL_2,
    &pic::SMALL_3,
    &pic::SMALL_4,
    &pic::SMALL_5,
    &pic::SMALL_6,
    &pic::SMALL_7,
    &pic::SMALL_8,
    &pic::SMALL_9,
];

#[derive(Default)]
pub struct Watch {
    /// Milliseconds before it was started last, and when that was
    sum: u64,
    since: Option<u64>,
    now: u64,
    /// Our milliseconds and the console's seconds at one moment not long ago
    mark: (u64, i64),
    /// The time at the end of every lap
    laps: Vec<u32>,
    press: Press<usize>,
    /// Lines of the slip above the upper edge
    from: usize,
    grows: f32,
    began: bool,
}
/// `7:05.32`
fn time(ms: u64) -> String {
    let (h, m, s, c) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms / 10 % 100);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}.{c:02}")
    } else {
        format!("{m}:{s:02}.{c:02}")
    }
}
impl Watch {
    fn all(&self) -> u64 {
        self.sum + self.since.map_or(0, |s| self.now.saturating_sub(s))
    }
    fn keep(&self, c: &mut Cx) {
        let mut w = Wr::new();
        w.u8(1).u8(self.since.is_some() as u8).u64(self.sum).u64(self.since.unwrap_or(0)).u64(self.now);
        w.u64(c.m.model.status().date.seconds() as u64);
        self.laps.iter().for_each(|&l| _ = w.u32(l));
        c.out.push(Intent::Keep(page::STOPWATCH, w.data));
    }
    /// It goes on while the page is closed, and while the console is off.
    fn read(&mut self, c: &Cx) -> Option<()> {
        let mut r = Rd::new(c.m.model.kept(page::STOPWATCH));
        if r.u8().ok()? != 1 {
            return None;
        }
        let runs = r.u8().ok()? == 1;
        let (sum, since, now) = (r.u64le().ok()?, r.u64le().ok()?, r.u64le().ok()?);
        let date = r.u64le().ok()?;
        (self.sum, self.now) = (sum, c.i.now);
        if runs {
            let gone = (c.m.model.status().date.seconds() as u64).saturating_sub(date) * 1000;
            // the clock of the console knows whole seconds only: as long as it has not been off, the finer one counts
            let here = c.i.now.saturating_sub(now);
            if c.i.now >= now && here.abs_diff(gone) <= 1500 {
                self.since = Some(since);
            } else {
                self.sum += now.saturating_sub(since) + gone;
                self.since = Some(c.i.now);
            }
        }
        while let (Ok(l), true) = (r.u32le(), self.laps.len() < MOST) {
            self.laps.push(l);
        }
        Some(())
    }
    /// Our milliseconds stand still while the console sleeps, its own clock does not.
    fn sleeps(&mut self, c: &Cx) {
        let new = (c.i.now, c.m.model.status().date.seconds());
        let ours = new.0.saturating_sub(self.mark.0) as i64;
        let gap = (new.1 - self.mark.1) * 1000 - ours;
        // whole seconds may lie one apart by themselves
        if gap > 1500 && self.since.is_some() {
            self.sum += gap as u64;
        }
        // both are looked at once a minute: no clock goes wrong by a second in this time
        if gap.abs() > 1500 || ours > 60_000 {
            self.mark = new;
        }
    }
    fn push(&mut self, c: &mut Cx, right: bool) {
        c.sound(&snd::PUSH, BUTTONS[right as usize].0, 1.0);
        match (right, self.since) {
            (true, Some(s)) => {
                self.sum += c.i.now.saturating_sub(s);
                self.since = None;
            }
            (true, None) => self.since = Some(c.i.now),
            (false, Some(_)) => {
                if self.laps.len() < MOST {
                    self.laps.push(self.all().min(u32::MAX as u64) as u32);
                    self.grows = 1.0;
                    self.from = 0;
                    c.sound(&snd::PRINT, 160.0, 0.6);
                }
            }
            (false, None) => {
                self.sum = 0;
                self.laps.clear();
                self.from = 0;
            }
        }
        self.now = c.i.now;
        self.keep(c);
    }
    fn slip(&self, p: &mut Pen) {
        let rows = ((SLIP.h - 16.0) / LINE) as usize;
        let n = self.laps.len();
        if n == 0 {
            return;
        }
        // the newest one at the top: the slip comes out of the watch's side of the desk downwards
        let high = 18.0 + n.min(rows) as f32 * LINE - self.grows * LINE;
        // with more of them it goes on beyond the edge of the screen
        let high = if self.from + rows < n { 240.0 } else { high };
        let at = Rect::new(SLIP.x, SLIP.y, SLIP.w, libm::roundf(high));
        kit::paper(p, at, Stock::White, Ruling::Plain, 0.0);
        let lap = |i: usize| self.laps[i] - if i > 0 { self.laps[i - 1] } else { 0 };
        // the quickest one and the slowest one, as soon as there is something to choose from
        let best = (0..n).min_by_key(|&i| lap(i)).filter(|_| n > 2);
        let worst = (0..n).max_by_key(|&i| lap(i)).filter(|_| n > 2);
        p.l.clip(Some(at.inset(1.0)));
        for row in 0..rows.min(n - self.from) {
            let i = n - 1 - self.from - row;
            let line = Rect::new(at.x + 8.0, at.y + 8.0 + (row as f32 - self.grows) * LINE, at.w - 16.0, LINE);
            p.t.label(p.l, Font::Small, line, Align::Left, kit::FAINT, &format!("{}", i + 1));
            p.t.label(p.l, Font::Body, Rect { w: 66.0, ..line }, Align::Right, kit::INK, &time(lap(i) as u64));
            p.t.label(p.l, Font::Small, line, Align::Right, kit::FAINT, &time(self.laps[i] as u64));
            if best == Some(i) || worst == Some(i) {
                let ink = if best == Some(i) { kit::RED } else { kit::PENCIL };
                let w = p.t.width(Font::Body, &time(lap(i) as u64)) as f32;
                let (x, y) = (line.x + 66.0, line.y + LINE - 2.0);
                kit::stroke(p, (x - w, y), (x, y - 1.0), i as u32, 1.0, ink);
            }
        }
        p.l.clip(None);
    }
    fn window(p: &mut Pen, (x, y): (f32, f32), ms: u64) {
        let s = time(ms);
        // hours push the hundredths out
        let s = if s.len() > 8 { &s[..s.len() - 3] } else { &s };
        let ink = Rgba::hex(0x23291E).fade(0.9);
        let wide = |b: u8| if b.is_ascii_digit() { 9.0 } else { 4.0 };
        let mut at = libm::roundf(x + s.bytes().map(wide).sum::<f32>() / 2.0);
        for b in s.bytes().rev() {
            at -= wide(b);
            match b {
                b'0'..=b'9' => p.l.sprite(DIGITS[(b - b'0') as usize], at, y, ink, 0.0),
                b':' => {
                    p.l.rect(Rect::new(at + 1.0, y + 4.0, 2.0, 2.0), ink, 0.0);
                    p.l.rect(Rect::new(at + 1.0, y + 10.0, 2.0, 2.0), ink, 0.0);
                }
                _ => p.l.rect(Rect::new(at + 1.0, y + 13.0, 2.0, 2.0), ink, 0.0),
            }
        }
    }
}
impl Thing for Watch {
    fn step(&mut self, c: &mut Cx) -> bool {
        let mut draw = self.idle(c);
        let did = self
            .press
            .step(&c.hand.finger, |(x, y)| BUTTONS.iter().position(|b| libm::hypotf(x - b.0, y - b.1) < 52.0));
        // a stopwatch answers when it is pressed, not when it is let go
        if let Did::Down(i) = did {
            self.push(c, i == 1);
            draw = true;
        }
        let (k, a) = (c.hand.keys.down, c.hand.keys.again);
        for (key, i) in [(Keys::X, 0), (Keys::A, 1)] {
            if k.has(key) {
                self.press.push(i);
                self.push(c, i == 1);
                draw = true;
            }
        }
        let by = a.has(Keys::DOWN) as i32 - a.has(Keys::UP) as i32;
        if by != 0 {
            let end = self.laps.len().saturating_sub(((SLIP.h - 16.0) / LINE) as usize) as i32;
            let to = (self.from as i32 + by).clamp(0, end) as usize;
            if core::mem::replace(&mut self.from, to) != to {
                c.noise(Sound::Paper);
                draw = true;
            }
        }
        if k.has(Keys::Y) {
            // tr: the paper of the stopwatch with the times on it
            let choices = vec![Choice::new(c.tr("종이 뜯기", "Tear off")).off(self.laps.is_empty())];
            c.desk.sheet = Some(Sheet::new(Rect::new(140.0, 60.0, 40.0, 40.0), choices));
            c.noise(Sound::Clip);
            draw = true;
        }
        draw | self.press.moves(c.m.dt)
    }
    fn picked(&mut self, c: &mut Cx, _: usize) {
        self.laps.clear();
        self.from = 0;
        c.sound(&snd::TEAR, 200.0, 0.9);
        self.keep(c);
    }
    fn idle(&mut self, c: &mut Cx) -> bool {
        if !core::mem::replace(&mut self.began, true) {
            self.read(c);
            self.mark = (c.i.now, c.m.model.status().date.seconds());
        }
        self.sleeps(c);
        self.now = c.i.now;
        kit::toward(&mut self.grows, 0.0, c.m.dt, 0.12) | self.since.is_some()
    }
    fn top(&mut self, p: &mut Pen, _: &Shared) {
        self.slip(p);
        let (x, y) = DIAL;
        p.l.sprite(&pic::WATCH, x - 100.0, y - 14.0 - 113.0, Rgba::WHITE, 0.0);
        let ms = self.all();
        Watch::window(p, (x, y + 27.0), ms);
        super::hand(p, &pic::NEEDLE_SMALL, (x, y - 26.0), (ms % 1_800_000) as f32 / 1_800_000.0, 1.0);
        // fifths of a second, as a watch ticks
        super::hand(p, &pic::NEEDLE, (x, y), (ms % 60_000 / 200) as f32 / 300.0, 2.0);
    }
    fn bottom(&mut self, p: &mut Pen, _: &Shared) {
        self.edge(p);
        for (i, &(x, y)) in BUTTONS.iter().enumerate() {
            let s = match (i, self.press.feel(i).down) {
                (0, false) => &pic::PUSH0,
                (0, true) => &pic::PUSH0_DOWN,
                (_, false) => &pic::PUSH1,
                _ => &pic::PUSH1_DOWN,
            };
            p.l.sprite(s, x - 53.0, y - 53.0, Rgba::WHITE, 0.0);
        }
        let ink = Rgba::hex(0x23272B);
        // tr(*): printed over the buttons of a stopwatch; short
        let names = [p.tr("기록 / 0으로", "LAP / RESET"), p.tr("시작 / 멈춤", "START / STOP")];
        for (name, (x, _)) in names.into_iter().zip(BUTTONS) {
            cut(p, Font::Bold, (x, 154.0), name, ink, 0.35);
        }
    }
    fn edge(&self, p: &mut Pen) {
        p.l.sprite(&pic::BAND, 20.0, 4.0, Rgba::WHITE, 0.0);
    }
}
