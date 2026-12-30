// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::art::qr as pic;
use ft_draw::{Align, Blend, Rgba};
use ft_text::turn;
use ft_view::words::{Pair, Words};
fn centre(p: &mut Pen, r: Rect, f: Font, c: Rgba, s: &str) {
    p.t.label(p.l, f, r, Align::Middle, c, s)
}
/// The actual camera texture belongs to the console, independent of the
/// page using it. Keep its aspect ratio and target marks on both pages.
pub(crate) fn preview(p: &mut Pen) {
    kit::paper(p, Rect::new(24., 12., 352., 216.), kit::Stock::White, kit::Ruling::Plain, 0.);
    p.l.quad(
        Tex::EYE,
        Blend::Solid,
        [(30., 18.), (370., 18.), (30., 222.), (370., 222.)],
        [(0., 0.), (400., 0.), (0., 240.), (400., 240.)],
        [Rgba::WHITE; 4],
        [0.; 4],
    );
    let at = Rect::new(114., 34., 174., 174.);
    corners(p, at.moved(1., 1.), Rgba::hex(0x253435));
    corners(p, at, Rgba::hex(0xffdf8a));
}
fn rows(p: &Pen, s: &str, width: i32) -> Vec<core::ops::Range<usize>> {
    ft_text::wrap::wrap(s, &|ch| p.t.letter(p.font(), ch), width, 4096)
}
fn words(p: &mut Pen, s: &str, rows: &[core::ops::Range<usize>], r: Rect, scroll: &mut usize) -> usize {
    let f = p.font();
    let pitch = if p.large { 22. } else { 19. };
    let n = (r.h / pitch) as usize;
    let limit = rows.len().saturating_sub(n);
    *scroll = (*scroll).min(limit);
    for (j, range) in rows.iter().skip(*scroll).take(n).enumerate() {
        let line = turn::line(s, range.clone());
        let side = if turn::from_right(&line) { Align::Right } else { Align::Left };
        p.t.label(p.l, f, Rect::new(r.x, r.y + j as f32 * pitch, r.w, pitch), side, kit::INK, &line)
    }
    limit
}
impl Key {
    fn name(self, w: &Words) -> &'static str {
        w.say(match self {
            // tr: key: takes the picture now and reads the QR code
            Self::Read => Pair("지금 읽기", "Scan now"),
            Self::Photo => Pair("사진 열기", "Pick photo"),
            // tr: key: changes between the inner and the outer camera
            Self::Swap => Pair("렌즈 전환", "Flip cam"),
            Self::Make => Pair("QR 만들기", "Make QR"),
            Self::Note => Pair("메모 저장", "Save note"),
            Self::Copy => Pair("복사", "Copy"),
            Self::Code => Pair("QR 보기", "Show QR"),
            // tr: key: shows the password of a Wi-Fi code
            Self::Show => Pair("암호 보기", "Password"),
            // tr: key: puts the text into the to-do list
            Self::Add => Pair("할 일로", "To-do list"),
            // tr: key: to the page before
            Self::Done => Pair("돌아가기", "Back"),
            Self::Prev => Pair("이전", "Previous"),
            Self::Next => Pair("다음", "Next"),
            // tr: key: puts the copied text in
            Self::Paste => Pair("붙이기", "Paste"),
            Self::Undo => Pair("되돌리기", "Undo"),
        })
    }
}
impl Till {
    fn message(&self, p: &Pen) -> String {
        if self.mode == Mode::Router {
            return "3DS Fliptune · PC".into();
        }
        let pair = match self.status {
            Status::Looking if self.mode == Mode::Photo => Pair("사진", "Photo"),
            Status::Looking => Pair("찾는 중", "Searching"),
            Status::Busy => Pair("할 일 읽는 중", "Loading to-do list"),
            Status::Miss => Pair("QR 없음", "No QR code found"),
            Status::Same => Pair("방금 읽은 QR", "Already scanned"),
            Status::Failed => Pair("카메라를 켤 수 없음", "Camera unavailable"),
            Status::Saved => Pair("메모에 저장됨", "Note saved"),
            Status::Copied => Pair("복사됨", "Copied"),
            Status::Missing => Pair("사진 없음", "Photo missing"),
            Status::NoSpace => Pair("카드 가득 참", "Card full"),
            Status::Full if self.mode == Mode::Paper => Pair("메모 저장 실패", "Note not saved"),
            Status::Full => Pair("카드를 읽을 수 없음", "Can't read the card"),
            Status::Writing => Pair("메모 저장 중", "Saving note"),
            Status::Empty => Pair("내용 없음", "No text"),
            Status::NoSongs => Pair("곡 없음", "No songs"),
            Status::NoMemory => Pair("메모리 부족", "Not enough memory"),
            Status::Ready => {
                let (i, n) = self.parts.count();
                if n > 0 {
                    return format!("QR   {i} / {n}");
                }
                if self.mode == Mode::Paper {
                    if self.limit > 0 {
                        return p.tr("위아래로 밀기", "Slide to scroll").into();
                    }
                    return p.tr("읽기 완료", "Scan complete").into();
                }
                if self.inside {
                    // tr: the inner camera looks for codes by itself
                    Pair("안쪽 · 자동 읽기", "Inner · Auto scan")
                } else {
                    // tr: the outer cameras look for codes by themselves
                    Pair("바깥 · 자동 읽기", "Outer · Auto scan")
                }
            }
        };
        p.say(pair).into()
    }
    // A torn sample under the same strip of tape while the lens or printer is busy.
    fn sample(&self, p: &mut Pen) {
        let text = p.say(match self.mode {
            Mode::Code if self.status == Status::NoMemory => Pair("메모리 부족", "Not enough memory"),
            Mode::Code => Pair("QR 만드는 중", "Making a QR code"),
            Mode::Photo if self.status == Status::Looking => Pair("사진 속 QR 찾는 중", "Scanning the photo"),
            Mode::Photo => Pair("다른 사진 고르기", "Try another photo"),
            _ if self.status == Status::Failed => Pair("사진에서 읽기", "Scan a photo"),
            // tr: hold the camera so that the code lies in the square
            _ => Pair("네모 안에 QR 맞추기", "Frame the QR code"),
        });
        slip(p, 29., 149.);
        kit::tape(p, (183., 33.), -0.08, 2);
        // Only the registration marks and a few blocks. The sketch carries no data.
        let on = Rect::new(151., 55., 98., 94.);
        if self.mode == Mode::Photo || self.status == Status::Failed {
            kit::paper(p, on, kit::Stock::White, kit::Ruling::Plain, 0.);
            kit::corners(p, on);
        } else {
            corners(p, on, kit::RED);
        }
        for (x, y) in [(168., 70.), (211., 70.), (168., 113.)] {
            let ring = Rect::new(x, y, 21., 21.);
            p.l.rect(ring, kit::INK, 0.);
            p.l.rect(ring.inset(3.), Rgba::hex(0xfffaee), 0.);
            p.l.rect(ring.inset(6.), kit::INK, 0.);
        }
        for (i, row) in [0b101001u8, 0b001101, 0b110010, 0b010111, 0b100100, 0b111001].into_iter().enumerate() {
            for j in 0..6 {
                if row & (1 << j) != 0 {
                    p.l.rect(Rect::new(196. + 6. * j as f32, 98. + 6. * i as f32, 6., 6.), kit::INK, 0.);
                }
            }
        }
        for (x, y, w, h) in [(195., 73., 6., 12.), (195., 90., 6., 6.), (168., 97., 12., 6.), (184., 97., 6., 6.)] {
            p.l.rect(Rect::new(x, y, w, h), kit::INK, 0.);
        }
        centre(p, Rect::new(91., 155., 218., 26.), p.font(), kit::INK, text);
    }
    fn receipt(&mut self, p: &mut Pen) {
        let Some(t) = &self.ticket else { return };
        let mut revealed = String::new();
        let value = if self.reveal {
            revealed.reserve(t.text.len() + t.password.len() + 1);
            revealed.push_str(&t.text);
            revealed.push('\n');
            revealed.push_str(&t.password);
            &revealed
        } else {
            &t.face
        };
        let lines = rows(p, value, 202);
        let trim = if t.password.is_empty() { 16. * (6 - lines.len().clamp(2, 6)) as f32 } else { 0. };
        let y = 4. + libm::roundf(230. * (1. - kit::ease(self.feed)) + trim * 0.5);
        slip(p, y, 186. - trim);
        for row in [40., 184. - trim] {
            for i in 0..35 {
                p.l.rect(Rect::new(96. + i as f32 * 6., row + y, 3., 1.), kit::FAINT.fade(0.7), 0.)
            }
        }
        centre(p, Rect::new(95., y + 12., 210., 24.), Font::Bold, kit::INK, t.title(p.words));
        self.limit = words(p, value, &lines, Rect::new(98., y + 46., 202., 132. - trim), &mut self.scroll);
        ft_qr::forget(&mut revealed);
        let d = p.m.model.status().date;
        let count = if self.limit > 0 {
            format!("{}–{} / {}", self.scroll + 1, self.scroll + lines.len() - self.limit, lines.len())
        } else {
            format!("{:04}.{:02}.{:02}", d.year, d.month, d.day)
        };
        p.t.label(p.l, Font::Small, Rect::new(173., y + 193. - trim, 124., 22.), Align::Right, kit::FAINT, &count);
    }
    pub(super) fn above(&mut self, p: &mut Pen) {
        kit::mat(p, kit::Side::Top);
        match self.mode {
            Mode::Live | Mode::Photo if matches!(self.seeing, Seeing::Yes(_)) => preview(p),
            Mode::Live | Mode::Photo => self.sample(p),
            Mode::Router => {
                slip(p, 32., 151.);
                kit::tape(p, (179., 34.), -0.06, 3);
                centre(p, Rect::new(91., 58., 218., 26.), Font::Bold, kit::BLUE, "3DS Fliptune · PC");
                let rows = [p.tr("본체의 서랍", "3DS · Drawer"), p.tr("공유기 누르기", "Tap the router"), "QR"];
                for (j, s) in rows.into_iter().enumerate() {
                    let f = kit::fit(p.t, &[p.font(), Font::Body, Font::Small], 218., s);
                    centre(p, Rect::new(91., 91. + 27. * j as f32, 218., 26.), f, kit::INK, s);
                }
            }
            Mode::Paper => self.receipt(p),
            Mode::Edit => {
                if let Some(d) = &mut self.draft {
                    d.writing.font = p.font();
                    let r = Rect::new(40., 8., 320., 224.);
                    let (ruling, start) = d.writing.ruling(r);
                    kit::paper(p, r, kit::Stock::Cream, ruling, start);
                    d.writing.fit(p, &mut d.editor);
                    d.writing.draw(p, &d.editor, kit::INK, true);
                    if d.editor.is_empty() {
                        p.write(p.font(), (64., 22.), 0., kit::FAINT, p.tr("QR로 만들 글", "Text for your QR code"));
                    }
                }
            }
            Mode::Code => {
                if self.status == Status::Empty {
                    kit::paper(p, Rect::new(60., 31., 280., 176.), kit::Stock::Cream, kit::Ruling::Lines(22.), 42.);
                    kit::tape(p, (164., 32.), -0.05, 1);
                    p.hand_on((78., 49.), -0.01, 242., kit::BLUE, p.tr("메모", "Note"));
                    return;
                }
                if self.side == 0 {
                    self.sample(p);
                    return;
                }
                let scale = 240 / (self.side + 8);
                let wide = (scale * self.side) as f32;
                let quiet = (4 * scale) as f32;
                let x = libm::floorf((400. - wide) * 0.5);
                let y = libm::floorf((240. - wide) * 0.5);
                let paper = Rect::new(x - quiet, y - quiet, wide + 2. * quiet, wide + 2. * quiet);
                p.l.rect(paper, Rgba::WHITE, 0.);
                // Stretch maps the centres of the edge texels to the edges of a sprite.
                // A QR needs every module at full width, including its outside rows.
                let n = self.side as f32;
                p.l.quad(
                    Tex::page(0),
                    Blend::Solid,
                    [(x, y), (x + wide, y), (x, y + wide), (x + wide, y + wide)],
                    [(0., 0.), (n, 0.), (0., n), (n, n)],
                    [Rgba::WHITE; 4],
                    [0.; 4],
                );
            }
        }
    }
    pub(super) fn below(&mut self, p: &mut Pen) {
        kit::mat(p, kit::Side::Bottom);
        match self.mode {
            Mode::Edit => {
                if let Some(d) = &self.draft {
                    d.board.draw(p)
                }
            }
            Mode::Code if self.status != Status::Empty => {
                kit::paper(p, Rect::new(20., 8., 280., 152.), kit::Stock::Cream, kit::Ruling::Plain, 0.);
                if let Some(t) = &self.ticket {
                    let name = if self.codes.len() > 1 {
                        format!("{}   {} / {}", t.title(p.words), self.index + 1, self.codes.len())
                    } else {
                        t.title(p.words).into()
                    };
                    p.hand_on((36., 17.), -0.012, 246., kit::BLUE, &name);
                    if let Some(s) = self.codes.get(self.index).and_then(|r| t.text.get(r.clone())) {
                        let lines = rows(p, s, 248);
                        self.limit = words(p, s, &lines, Rect::new(36., 40., 248., 113.), &mut self.scroll)
                    }
                }
            }
            _ => {
                p.l.sprite(&pic::TILL, 38., 8., Rgba::WHITE, 0.);
                p.hand((75., 93.), -0.012, 114., kit::BLUE, "Quick Print");
                let text = self.message(p);
                centre(p, Rect::new(85., 43., 150., 29.), Font::Body, kit::INK, &text);
            }
        }
        for (&k, &r) in self.buttons().iter().zip(self.places()) {
            let mut feel = self.press.feel(k);
            if k == Key::Show && self.reveal {
                feel.down = true
            }
            let name = match k {
                // tr: key: makes a mixtape of these songs
                Key::Add if self.ticket.as_ref().is_some_and(|t| t.songs) && !self.caller => {
                    p.tr("믹스테이프로", "To mixtape")
                }
                // tr: key
                Key::Read if self.status == Status::Failed => p.tr("다시 켜기", "Retry"),
                // tr: key: reads the next QR code
                Key::Read if self.status == Status::Same => p.tr("다시 읽기", "Rescan"),
                Key::Note if self.saved => p.tr("저장됨", "Saved"),
                _ => k.name(p.words),
            };
            feel.off = self.disabled(k);
            kit::button_with(p, r, name, feel, self.choice.round(k))
        }
        if self.mode == Mode::Edit {
            if let Some(r) = self.draft.as_ref().and_then(|d| d.cursor) {
                kit::circle_with(p, r, 2, 1., if r.y > 45. { Rgba::hex(0xffdf8a) } else { kit::PENCIL })
            }
        }
        self.bar.draw(p);
        if let Some(s) = &mut self.sheet {
            s.draw(p)
        }
    }
}
fn slip(p: &mut Pen, y: f32, h: f32) {
    p.l.sprite(&pic::HEAD, 78., y, Rgba::WHITE, 0.);
    p.l.stretch(&pic::EDGE, Rect::new(78., y + 10., 248., h), Rgba::WHITE, 0.);
    p.l.rect(Rect::new(84., y + 10., 232., h), Rgba::hex(0xfffaee).fade(0.84), 0.);
    p.l.sprite(&pic::FOOT, 78., y + h + 10., Rgba::WHITE, 0.);
}
fn corners(p: &mut Pen, r: Rect, ink: Rgba) {
    for (x, dx) in [(r.x, 0.), (r.x + r.w - 2., -18.)] {
        for (y, dy) in [(r.y, 0.), (r.y + r.h - 2., -18.)] {
            p.l.rect(Rect::new(x + dx, y, 20., 2.), ink, 0.);
            p.l.rect(Rect::new(x, y + dy, 2., 20.), ink, 0.);
        }
    }
}
