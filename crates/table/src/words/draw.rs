// SPDX-License-Identifier: GPL-3.0-only
//! The clipboard with the lines and their times, the stamp, and above it the line that is sung over a strip of the sound
use super::{Key, State, Timing, PIECE, STAMP};
use crate::{
    art::note as art,
    kit::{self, Pen, Ruling, Side, Stock, Writing},
    qr,
};
use alloc::{format, string::String};
use ft_base::Error;
use ft_draw::{Align, Font, Rect, Rgba};
use ft_text::lyrics::plain;
use ft_view::model::Playing;

/// The lines on the paper; the times stand left of `TIMES`
pub const ROWS: Rect = Rect::new(12.0, 34.0, 296.0, 130.0);
pub const TIMES: f32 = 66.0;
const PAPER: Rect = Rect::new(8.0, 8.0, 304.0, 158.0);
/// The strip of the sound: its place, where now is, and points for a second
const STRIP: Rect = Rect::new(28.0, 158.0, 344.0, 66.0);
const NOW: f32 = 200.0;
const SECOND: f32 = 40.0;
const CARD: Rect = Rect::new(28.0, 14.0, 344.0, 130.0);
const MARKER: Rgba = Rgba([255, 214, 64, 120]);

/// How high a line is
pub fn high(large: bool) -> f32 {
    if large {
        32.5
    } else {
        26.0
    }
}
/// The erasers over the keys while the text is corrected
pub fn above_keys() -> [(Key, Rect); 3] {
    let at = |x, w| Rect::new(x, 14.0, w, kit::HIGH);
    [(Key::Back, at(4.0, 88.0)), (Key::Paste, at(98.0, 88.0)), (Key::Done, at(228.0, 88.0))]
}
/// `0:52.1`
fn time(p: &Pen, ms: u32) -> String {
    format!("{}:{:0>4}", ms / 60_000, format!("{}", p.words.tenths(ms % 60_000 / 100)))
}
/// A line in two pieces where it is too long for one, broken at the blank that is nearest to its middle
fn halves(s: &str) -> (&str, &str) {
    let half = s.len() / 2;
    let at = s.char_indices().filter(|c| c.1 == ' ').map(|c| c.0).min_by_key(|i| i.abs_diff(half));
    at.map_or((s, ""), |at| (&s[..at], s[at..].trim_start()))
}
impl Timing {
    fn is_playing(&self, p: &Pen) -> bool {
        !self.is_other(p.m) && p.m.model.now().state != Playing::Nothing
    }
    pub(super) fn above(&mut self, p: &mut Pen) {
        kit::mat(p, Side::Top);
        if self.writer.is_some() {
            return self.text(p);
        }
        kit::paper(p, CARD, Stock::White, Ruling::Plain, 0.0);
        let label = |p: &mut Pen, s: &str| _ = kit::label(p, (200.0, CARD.y + CARD.h / 2.0), 320.0, s, 0.0);
        match &self.state {
            State::Reading(_) if self.waited > 400 => label(p, p.tr("읽는 중", "Loading")),
            State::Shut(e) => {
                let s = match e {
                    Error::TooBig => p.tr("글이 너무 길어 고칠 수 없음", "Text too long to edit"),
                    Error::NoMemory => p.tr("메모리 부족", "Not enough memory"),
                    _ => p.tr("읽을 수 없는 파일", "Can't read this file"),
                };
                label(p, s);
            }
            State::Here => {
                self.karaoke(p);
                self.strip(p);
            }
            _ => {}
        }
        self.says(p);
    }
    /// The line that is sung, as large as on the stage, and the one after it
    fn karaoke(&self, p: &mut Pen) {
        let ms = p.m.model.now().ms;
        let at = self.at(ms).filter(|_| self.is_playing(p));
        let room = CARD.w - 32.0;
        let line = |y: f32, h: f32| Rect::new(CARD.x + 16.0, y, room, h);
        let next = match at {
            Some(i) => self.raw.lines[i + 1..].iter().find(|l| l.ms.is_some()),
            None => self.raw.lines.iter().find(|l| l.ms.is_some()),
        };
        // in the middle of so much room, in two lines where one is too short
        let put = |p: &mut Pen, f: Font, y: f32, h: f32, c: Rgba, s: &str| {
            let (a, b) = if p.t.width(f, s) as f32 > room { halves(s) } else { (s, "") };
            let y = if b.is_empty() { y + h / 2.0 } else { y };
            // both in the same letters
            let longer = if p.t.width(f, a) > p.t.width(f, b) { a } else { b };
            let f = p.t.fitting(f, room, longer);
            for (i, s) in [a, b].into_iter().enumerate() {
                let s = kit::fitting(p.t, f, s, room).into_owned();
                p.t.label(p.l, f, line(y + h * i as f32, h), Align::Middle, c, &s);
            }
        };
        match at {
            Some(i) => put(p, Font::Title, CARD.y + 20.0, 27.0, kit::INK, &plain(&self.raw.lines[i].text)),
            // before the first line, as on such machines: what will be sung
            None => {
                put(p, Font::Title, CARD.y + 8.0, 27.0, kit::INK, &self.song.title);
                p.t.label(p.l, Font::Body, line(CARD.y + 62.0, 18.0), Align::Middle, kit::FAINT, &self.song.artist);
            }
        }
        if let Some(l) = next {
            put(p, p.font(), CARD.y + 84.0, if p.large { 20.0 } else { 18.0 }, kit::FAINT, &plain(&l.text));
        }
    }
    /// The last seconds of the sound, and the times in it
    fn strip(&self, p: &mut Pen) {
        kit::paper(p, STRIP, Stock::Cream, Ruling::Plain, 0.0);
        let ms = if self.is_playing(p) { p.m.model.now().ms } else { 0 };
        let left = STRIP.x + 1.0;
        let right = STRIP.x + STRIP.w - 1.0;
        // all of it moves by whole points, or the thin lines would flicker
        let begin = NOW - libm::roundf(ms as f32 * SECOND / 1000.0);
        let x = |t: u32| begin + libm::roundf(t as f32 * SECOND / 1000.0);
        p.l.clip(Some(Rect::new(left, STRIP.y, right - left, STRIP.h)));
        let foot = STRIP.y + STRIP.h - 15.0;
        let first = ms.saturating_sub(5000) / 1000;
        for s in first..=first + 10 {
            let x = x(s * 1000);
            let five = s % 5 == 0;
            p.l.rect(Rect::new(x, foot, 1.0, if five { 5.0 } else { 3.0 }), kit::FAINT, 0.0);
            if five {
                let at = Rect::new(x + 3.0, foot + 1.0, 60.0, 12.0);
                p.t.label(p.l, Font::Small, at, Align::Left, kit::FAINT, &format!("{}:{:02}", s / 60, s % 60));
            }
        }
        // the shape stands on the line of the ruler
        p.l.rect(Rect::new(left, foot, right - left, 1.0), kit::FAINT.fade(0.6), 0.0);
        let from = (ms.saturating_sub(4400) / PIECE) as usize;
        for (i, v) in self.shape.iter().enumerate().skip(from).take(176).filter(|v| *v.1 > 1) {
            let h = 2.0 + *v as f32 * 0.135;
            p.l.rect(Rect::new(x(i as u32 * PIECE), foot - h, 1.0, h), kit::PENCIL.fade(0.55), 0.0);
        }
        let mut seen = self.raw.lines.iter().enumerate().filter_map(|(i, l)| Some((i, l.ms?, &l.text))).peekable();
        while let Some((i, t, s)) = seen.next() {
            let at = x(t);
            let end = seen.peek().map_or(f32::MAX, |n| x(n.1));
            if at > right || end < left {
                continue;
            }
            let c = if Some(i) == self.last { kit::RED } else { kit::RED.fade(0.55) };
            p.l.rect(Rect::new(at, STRIP.y + 3.0, 1.0, STRIP.h - 18.0), c, 0.0);
            let room = (end - at - 6.0).min(150.0);
            if room > 26.0 {
                let s = kit::fitting(p.t, Font::Small, &plain(s), room).into_owned();
                p.t.draw(p.l, Font::Small, at + 3.0, STRIP.y + 3.0, c, &s);
            }
        }
        p.l.clip(None);
        // now
        p.l.rect(Rect::new(NOW - 1.0, STRIP.y - 3.0, 2.0, STRIP.h + 6.0), kit::BLUE, 0.0);
        p.l.rect(Rect::new(NOW - 3.0, STRIP.y - 5.0, 6.0, 3.0), kit::BLUE, 0.0);
    }
    /// The text while it is corrected, on the same paper
    fn text(&mut self, p: &mut Pen) {
        let sheet = Rect::new(36.0, 14.0, 328.0, 240.0);
        kit::paper(p, sheet, Stock::White, Ruling::Plain, 0.0);
        let step = if p.large { 22.0 } else { 18.0 };
        let f = p.font();
        let Some(w) = &mut self.writer else { return };
        let new = Writing::lines(Rect::new(60.0, 40.0, 280.0, 198.0), f, step);
        (w.writing.at, w.writing.font, w.writing.step) = (new.at, f, step);
        w.writing.fit(p, &mut w.editor);
        let (ruling, from) = w.writing.ruling(sheet);
        kit::sheet_of(p, sheet, Stock::White, ruling, from);
        let head = Rect::new(60.0, 22.0, 280.0, 14.0);
        let page = w.writing.page(&w.editor);
        let mut room = 280.0;
        p.turn(400.0);
        if page.1 > 1 {
            let s = format!("{}/{}", page.0 + 1, page.1);
            room -= p.t.width(Font::Small, &s) as f32 + 12.0;
            p.t.label(p.l, Font::Small, head, Align::Right, kit::FAINT, &s);
        }
        let title = format!("♪ {}", self.song.title);
        p.t.label(p.l, Font::Small, Rect { w: room, ..head }, Align::Left, kit::FAINT, &title);
        p.turn_back();
        w.writing.draw(p, &w.editor, kit::INK, self.blink % 2 == 0);
        self.says(p);
    }
    fn says(&self, p: &mut Pen) {
        let failed = self.keep.as_ref().filter(|k| k.unsaved()).and_then(|k| k.failed()).map(|e| match e {
            Error::Full => p.tr("카드 가득 참", "Card full"),
            _ => p.tr("저장하지 못함", "Not saved"),
        });
        let locked = self.locked.then(|| p.tr("카드에 쓸 수 없음", "Can't write to the card"));
        if let Some(s) = failed.or(locked).or(self.said.map(|s| p.say(s.0))) {
            kit::label(p, (200.0, if self.writer.is_some() { 219.0 } else { CARD.y + 12.0 }), 320.0, s, 0.0);
        }
    }
    pub(super) fn beneath(&mut self, p: &mut Pen) {
        kit::mat(p, Side::Bottom);
        self.large = p.large;
        if let Some(w) = &self.writer {
            w.draw_keys(p);
            for (k, r) in above_keys() {
                let mut feel = self.press.feel(k);
                let name = match k {
                    Key::Back => {
                        feel.off = !w.editor.can_undo();
                        p.tr("되돌리기", "Undo")
                    }
                    Key::Paste => {
                        feel.off = qr::copied().is_empty();
                        p.tr("붙이기", "Paste")
                    }
                    _ => p.tr("완료", "Done"),
                };
                kit::button(p, r, name, feel);
            }
        } else {
            self.board(p);
        }
        self.bar.draw(p);
        if let Some((s, _)) = &mut self.sheet {
            s.draw(p);
        }
    }
    fn board(&mut self, p: &mut Pen) {
        let board = Rect::new(2.0, -6.0, 316.0, 212.0);
        kit::paper(p, board, Stock::Kraft, Ruling::Plain, 0.0);
        let high = high(self.large);
        let first = (self.roll / high) as usize;
        let from = first as f32 * high - self.roll;
        kit::shadow(p, PAPER, 1.0);
        // the lines of the paper go with it
        kit::sheet_of(p, PAPER, Stock::White, Ruling::Lines(high), ROWS.y - PAPER.y + from + high);
        p.turn(320.0);
        p.l.rect(Rect::new(TIMES, PAPER.y, 1.0, PAPER.h), kit::RED.fade(0.28), 0.0);
        if matches!(self.state, State::Here) {
            p.l.clip(Some(Rect::new(PAPER.x, ROWS.y - 6.0, PAPER.w, PAPER.y + PAPER.h - ROWS.y + 5.0)));
            for (i, l) in self.raw.lines.iter().enumerate().skip(first) {
                let y = libm::roundf(ROWS.y + i as f32 * high - self.roll);
                if y > PAPER.y + PAPER.h {
                    break;
                }
                self.line(p, i, y, high, l.ms, &plain(&l.text));
            }
            p.l.clip(None);
        }
        p.turn_back();
        p.l.sprite(&art::CLAMP, 94.0, -5.0, Rgba::WHITE, 0.0);
        self.tools(p);
    }
    fn tools(&mut self, p: &mut Pen) {
        let left = crate::paint::is_left(p.m);
        let keys = self.board_keys();
        let back = (p.tr("5초 뒤로", "Back 5 s"), 64.0);
        let menu = (p.tr("더", "More"), 48.0);
        let (less, more);
        let names: &[(&str, f32)] = if keys[0] == Key::Keyboard {
            &[(p.tr("글자판", "Keyboard"), 88.0), back, menu]
        } else {
            let tenth = p.words.tenths(1);
            (less, more) = (format!("−{tenth}"), format!("+{tenth}"));
            &[(&less, 48.0), (&more, 48.0), back, menu]
        };
        let row = kit::beside(p.t, Rect::new(if left { 78.0 } else { 2.0 }, 172.0, 240.0, kit::HIGH), names);
        for (i, &k) in keys.iter().enumerate() {
            self.row[i] = row[i];
            let mut feel = self.press.feel(k);
            feel.off = matches!(k, Key::Earlier | Key::Later) && (self.last.is_none() || self.locked);
            kit::button(p, row[i], names[i].0, feel);
        }
        // nothing to stamp for when the card takes nothing: it does not lie there
        self.block = Rect::default();
        if !self.locked {
            self.block = Rect { x: if left { 1.0 } else { STAMP.x }, ..STAMP };
            self.stamp(p, self.block);
        }
    }
    fn line(&self, p: &mut Pen, i: usize, y: f32, high: f32, ms: Option<u32>, s: &str) {
        let f = p.font();
        if i == self.next && !self.locked {
            p.l.rect(Rect::new(TIMES + 3.0, y + 4.0, PAPER.x + PAPER.w - TIMES - 7.0, high - 7.0), MARKER, 0.0);
        }
        // the ink of a line that has its time is dry
        let ink = if ms.is_some() && i != self.next { kit::FAINT.mix(kit::INK, 0.35) } else { kit::INK };
        let room = PAPER.x + PAPER.w - TIMES - 14.0;
        let s = kit::fitting(p.t, f, s, room).into_owned();
        p.t.label(p.l, f, Rect::new(TIMES + 8.0, y + 1.0, room, high), Align::Left, ink, &s);
        let Some(ms) = ms else { return };
        let mut at = Rect::new(PAPER.x + 3.0, y + 1.0, TIMES - PAPER.x - 8.0, high);
        let c = if Some(i) == self.last { kit::RED } else { kit::RED.fade(0.6) };
        if let Some((_, way, x)) = self.rub.filter(|r| r.0 == i) {
            // the rubber goes over it
            at = at.moved(if (x as i32 / 3) % 2 == 0 { 0.5 } else { -0.5 }, 0.0);
            p.t.label(p.l, f, at, Align::Right, c.fade(1.0 - 0.7 * (way / super::RUBBED).min(1.0)), &time(p, ms));
            return;
        }
        let t = time(p, ms);
        p.t.label(p.l, f, at, Align::Right, c, &t);
        if Some(i) == self.last && !self.locked {
            let w = p.t.width(f, &t) as f32;
            let round = Rect::new(at.x + at.w - w - 4.0, y + 4.0, w + 8.0, high - 7.0);
            kit::circle_with(p, round, i as u32, 1.0, kit::PENCIL.fade(0.8));
        }
    }
    /// The wooden stamp. It lies high until somebody presses it.
    fn stamp(&self, p: &mut Pen, r: Rect) {
        let down = self.stamp.max(self.press.feel(Key::Stamp).down as u8 as f32);
        let up = 3.0 * (1.0 - down);
        let at = r.moved(-up * 0.4, 2.0 - up);
        kit::shadow(p, at.inset(4.0), 2.0 + 2.5 * up);
        p.l.sprite(&art::STAMP, libm::roundf(at.x), libm::roundf(at.y), Rgba::WHITE, 0.0);
    }
}
