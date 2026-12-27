// SPDX-License-Identifier: GPL-3.0-only
//! The open book: all of it above, and below the half that lies under the hand.
use super::*;
use ft_draw::{mat::sin_cos, Align};
use ft_text::tongue::Script;
use ft_view::words::Words;
use paint::canvas::rgb;
pub(super) fn names(p: &Words) -> [&'static str; 5] {
    [
        // tr: rubber stamps of a teacher: what a teacher in that country stamps under good work, at most 14 letters
        p.tr("참 잘했어요", "Very good"),
        p.tr("멋져요", "Great!"),
        p.tr("최고예요", "Super!"),
        p.tr("고마워요", "Thank you"),
        // tr: rubber stamp of a teacher: encouragement
        p.tr("힘내요", "Keep going"),
    ]
}
/// A photograph that is being stuck in, from above down, a row of tiles for each picture of the screen: all of it at once
/// takes longer than a picture may.
pub(super) struct Sticking {
    photo: files::Dots,
    /// 0: the whole picture; else a small one with a white border, on the left or the right
    place: usize,
    /// The next row, on the paper
    y: usize,
}
impl Sticking {
    /// Width and height of the photograph, its border, the left and the upper end on the paper
    fn lies(place: usize) -> [usize; 5] {
        let (w, h, border) = if place == 0 { (W, H, 0) } else { (100, 75, 4) };
        let x = [0, 6, W.saturating_sub(w + 2 * border + 6)][place.min(2)];
        [w, h, border, x, (H - h - 3 * border) / 2]
    }
    /// It is one step for undo, open from here on.
    pub fn begin(c: &mut Canvas, photo: files::Dots, place: usize) -> Option<Sticking> {
        let (w, h, src) = &photo;
        if *w == 0 || *h == 0 || src.len() < w * h || !c.begin() {
            return None;
        }
        c.active = (place != 0) as u8;
        Some(Sticking { photo, place, y: Self::lies(place)[4] })
    }
    /// True while there is more.
    pub fn step(&mut self, c: &mut Canvas) -> bool {
        let [dw, dh, border, x, top] = Self::lies(self.place);
        let (pw, end) = (dw + 2 * border, top + dh + 3 * border);
        let (w, h, src) = (self.photo.0, self.photo.1, &self.photo.2);
        let (sw, sh) = if w * dh > h * dw { ((h * dw / dh).max(1), h) } else { (w, (w * dh / dw).max(1)) };
        let to = (self.y / 16 * 16 + 16).min(end);
        let mut dots = vec![rgb(255, 252, 238); pw * (to - self.y)];
        for (row, y) in dots.chunks_exact_mut(pw).zip(self.y - top..) {
            if (border..border + dh).contains(&y) {
                let from = &src[((h - sh) / 2 + (y - border) * sh / dh) * w + (w - sw) / 2..][..sw];
                for (x, v) in row[border..border + dw].iter_mut().enumerate() {
                    *v = from[x * sw / dw] | 0x8000;
                }
            }
        }
        c.paste(&dots, pw, x as i32, self.y as i32, 1);
        self.y = to;
        if to < end {
            return true;
        }
        c.active = 0;
        c.end();
        false
    }
}
pub(super) fn corners(r: Rect) -> [(f32, f32); 4] {
    [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)]
}
fn layers(p: &mut Pen, page: u16, r: Rect, w: usize, h: usize) {
    let uv = corners(Rect::new(0., 0., w as f32, h as f32));
    for n in page..page + 2 {
        p.l.quad(Tex::page(n), Blend::Alpha, corners(r), uv, [Rgba::WHITE; 4], [0.; 4]);
    }
}
fn frame(p: &mut Pen, r: Rect, drawn: bool) {
    p.l.rect(r.inset(-2.), Rgba::hex(0x78a398), 0.);
    p.l.rect(r.inset(-1.), Rgba::hex(0xfffdf6), 0.);
    if drawn {
        layers(p, 0, r, W, H);
    }
}
/// What such a book has under the picture, where the writing comes from: squares, manuscript paper with a narrow strip for small
/// kana, or lines with a dotted one between them for children who learn how high a letter is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Rows {
    Squares,
    Kana,
    Lines,
}
pub(super) fn squared(s: &str) -> bool {
    rows(s, Script::Hangul) != Rows::Lines
}
/// By the letters of the text; before there are any, by those of the language on the screens
pub(super) fn rows(s: &str, script: Script) -> Rows {
    let mut other = false;
    let mut han = false;
    for c in s.chars() {
        match c as u32 {
            0x1100..=0x11ff | 0x3130..=0x318f | 0xac00..=0xd7ff => return Rows::Squares,
            0x3040..=0x30ff
            | 0x3100..=0x312f
            | 0x31a0..=0x31ff
            | 0x3400..=0x9fff
            | 0xf900..=0xfaff
            | 0x20000..=0x323af => han = true,
            _ => other |= c.is_alphabetic(),
        }
    }
    match script {
        _ if han => Rows::Kana,
        _ if other => Rows::Lines,
        Script::Hangul => Rows::Squares,
        Script::Kana | Script::Hans | Script::Hant => Rows::Kana,
        _ => Rows::Lines,
    }
}
/// Room for the text, by a scale of what it is on the sheet of the DSi edition: twelve squares of twenty points, six rows
fn ruling((x, y): (f32, f32), k: f32, rows: Rows, high: f32) -> kit::Writing {
    let at = Rect::new(x, y, 240. * k, high * k);
    let lines = rows == Rows::Lines;
    let mut w = kit::Writing::lines(at, Font::Pen, if lines { 24. } else { 20. } * k);
    (w.squares, w.size) = (if lines { 0 } else { 12 }, k);
    w
}
fn grid(p: &mut Pen, w: &kit::Writing, rows: Rows, k: f32) {
    let r = Rect { w: libm::roundf(w.at.w), ..w.at };
    let pitch = if rows == Rows::Lines { w.step } else { w.step * 1.25 };
    let many = w.high();
    let line = |p: &mut Pen, x, y, w, h, c| p.l.rect(Rect::new(x, y, w, h), c, 0.);
    match rows {
        Rows::Squares | Rows::Kana => {
            let tint = if rows == Rows::Kana { Rgba([186, 104, 66, 132]) } else { Rgba([61, 149, 126, 112]) };
            for row in 0..many {
                let y = r.y + row as f32 * pitch;
                line(p, r.x, y, r.w + 1., 1., tint);
                line(p, r.x, y + w.step, r.w + 1., 1., tint);
                for col in 1..12 {
                    line(p, r.x + col as f32 * w.step, y + 1., 1., w.step - 1., tint);
                }
                // the frame of manuscript paper goes on through the strips between the rows
                let on = if rows == Rows::Kana && row + 1 < many { pitch } else { w.step };
                for x in [r.x, r.x + 12. * w.step] {
                    line(p, x, y + 1., 1., on - 1., tint);
                }
            }
        }
        Rows::Lines => {
            let (tint, dash) = (Rgba([72, 122, 176, 130]), Rgba([72, 122, 176, 92]));
            for row in 0..many {
                let y = r.y + (row + 1) as f32 * pitch;
                line(p, r.x, y - 1., r.w + 1., 1., tint);
                let half = libm::roundf(y - 1. - 9.5 * k);
                for i in 0..(r.w / 7.) as usize {
                    line(p, r.x + 1. + i as f32 * 7., half, 3., 1., dash);
                }
            }
            let high = many as f32 * pitch;
            // the margin is where the writing begins
            let edge = if p.from_right() { r.x + r.w + 3. } else { r.x - 4. };
            line(p, edge, r.y - 2., 1., high + 4., Rgba([206, 84, 76, 120]));
        }
    }
}
/// A leaf of paper that goes over the wire, or the cover: `far` its outer edge from the middle, `lift` how much nearer to the eye
/// that is.
fn swung(g: f32, (top, high): (f32, f32), far: f32, lift: f32) -> [(f32, f32); 4] {
    let (l, r, up) = (g.min(g + far), g.max(g + far), lift);
    let (a, b) = if far < 0. { (up, 0.) } else { (0., up) };
    [(l, top - a), (r, top - b), (l, top + high + a), (r, top + high + b)]
}
fn blank_words(d: &Diary) -> bool {
    d.writer.editor.is_empty() && d.leaf.as_ref().is_none_or(|l| l.ink.canvas.is_empty())
}
/// Middle, lean and colour of the crayons that have rolled out of the box onto an empty picture
pub(super) const LOOSE: [((f32, f32), f32, usize); 3] =
    [((122., 118.), 1.02, 2), ((196., 84.), -0.62, 13), ((219., 131.), 1.38, 21)];
fn lies(p: &mut Pen, tool: Tool, (x, y): (f32, f32), lean: f32, colour: u16) {
    let (s, c) = sin_cos(lean);
    tool.lies(p, (x + 27. * s, y - 27. * c), colour, lean);
}

impl Diary {
    fn heading(&self, p: &Pen) -> String {
        // tr: {0}: a year, {1}: the weekday and the day of the month: Sat, Dec 26, 2026
        p.words.trf("{0}년 {1}", "{1}, {0}", &[&self.date.year, &p.words.day_of_week(&self.date)])
    }
    /// The left page above. `live`: with what somebody has drawn, or the bare print of the leaf under it
    /// What is printed on the left page
    fn plate(&self, p: &mut Pen, dx: f32, weather: u8, k: f32) {
        let title = p.tr("그림일기", "Picture diary");
        // a long name takes the places of the two small pictures as well
        let long = p.t.width(Font::Small, title) as f32 > 102.;
        let place = if long { Rect::new(31. + dx, 20., 155., 18.) } else { Rect::new(56. + dx, 20., 102., 18.) };
        print::label(p, place, title, print::EDGE.fade(k));
        if !long {
            p.l.sprite(&art::diary::SNAIL, 31. + dx, 21., Rgba::WHITE.fade(k), 0.);
            p.l.sprite(&art::diary::FLOWERS, 159. + dx, 21., Rgba::WHITE.fade(k), 0.);
        }
        print::rule(p, 31. + dx, 40., 155., k);
        p.turned(218. + 2. * dx, |p| {
            // Leave room for “Hali ya hewa” in both views. Keep the last symbol at the edge of the rule.
            print::label(p, Rect::new(25. + dx, 176., 62., 25.), p.tr("날씨", "Weather"), print::PRINT.fade(k));
            if k > 0.5 {
                print::sky(p, 99. + dx, 188., 20., weather, self.ring);
            }
        });
        print::rule(p, 31. + dx, 207., 156., k);
    }
    fn left(&self, p: &mut Pen, dx: f32, live: bool) {
        let weather = if live { self.keep.note.weather } else { 0 };
        self.plate(p, dx, weather, 1.);
        frame(p, Rect::new(30. + dx, 71., 157., 87.), live);
        if live {
            print::label(p, Rect::new(29. + dx, 45., 160., 20.), &self.heading(p), kit::INK);
        }
    }
    fn right(&mut self, p: &mut Pen, dx: f32, live: bool, rows: Rows) {
        print::label(p, Rect::new(220. + dx, 19., 152., 19.), p.tr("오늘의 일기", "Today’s entry"), print::EDGE);
        print::rule(p, 215. + dx, 40., 159., 1.);
        let mut w = ruling((211. + dx, 54.), 0.7, rows, 146.);
        w.fit(p, &mut self.writer.editor);
        grid(p, &w, rows, 0.7);
        if live {
            w.draw(p, &self.writer.editor, kit::INK, false);
            layers(p, 3, Rect::new(205.4 + dx, 36.5, 179.2, 134.4), 256, 192);
            print::song(p, (219. + dx, 182.), 158., &self.keep.note.song.title);
        }
    }
    /// A leaf on its way from one side to the other
    fn turning(&self, p: &mut Pen, g: f32, t: f32, ahead: bool, rows: Rows) {
        let turn = core::f32::consts::PI * if ahead { t } else { 1. - t };
        let (s, c) = sin_cos(turn);
        let far = 180. * c;
        let shade = Rgba([48, 34, 12, (70. * s) as u8]);
        let over = Rect::new(g.min(g + far * 1.12), 14., (far * 1.12).abs(), 206.);
        p.l.rect(over, shade, 0.);
        let at = swung(g, (13., 208.), far, 11. * s);
        // the side that looks to the lamp stays light
        let tint = Rgba::WHITE.mix(Rgba::hex(0xa8966c), s * if c > 0. { 0.35 } else { 0.7 });
        p.l.card(kit::Stock::Cream.tex(), at, corners(Rect::new(9., 13., 180., 208.)), tint, [0.; 4]);
        // what is printed can be read as soon as the leaf lies almost flat
        let k = (c.abs() * 12. - 11.).max(0.);
        if k > 0. && c > 0. {
            print::label(
                p,
                Rect::new(g + 18., 19., 152., 19.),
                p.tr("오늘의 일기", "Today’s entry"),
                print::EDGE.fade(k),
            );
            print::rule(p, g + 13., 40., 159., k);
        } else if k > 0. {
            self.plate(p, g - 202., 0, k);
        }
        if c < 0. {
            let (x, w) = (g + far * (172. / 180.), -far * (157. / 180.));
            frame(p, Rect::new(x, 71., w.max(1.), 87.), ahead == (t >= 0.5));
        } else {
            let mut line = |x: f32, y: f32, w: f32, h: f32| {
                p.l.rect(Rect::new(g + (9. + x) * c, y, w, h), Rgba([61, 149, 126, 100]), 0.);
            };
            for row in 0..6 {
                if rows == Rows::Lines {
                    line(0., 69.8 + row as f32 * 16.8, 168. * c, 1.);
                    continue;
                }
                let y = 54. + row as f32 * 17.5;
                line(0., y, 168. * c, 1.);
                line(0., y + 14., 168. * c, 1.);
                (0..13).for_each(|n| line(n as f32 * 14., y + 1., 1., 13.));
            }
        }
    }
    pub(super) fn above(&mut self, p: &mut Pen) {
        kit::mat(p, kit::Side::Top);
        let t = kit::ease(self.open);
        let (s, c) = sin_cos(t * core::f32::consts::PI);
        let dx = libm::roundf(-93. * (1. - t));
        let g = 202. + dx;
        // half of the cover has come over: the left page lies on it
        let k = (-c).max(0.);
        let open = self.open >= 1.;
        let from = g + 4. * (1. - k) - 180. * k;
        print::stock(p, Rect::new(from, 13., 385. + dx - from, 208.), g);
        let rows = rows(self.writer.editor.text(), p.words.tongue.script);
        if self.open > 0. && self.leaf.is_some() {
            let (mut left, mut right) = (true, true);
            if let Some(l) = &self.leafing {
                // under a leaf that goes there is nothing yet, and nothing any more under one that comes
                *(if l.ahead == (l.t < 0.5) { &mut right } else { &mut left }) = false;
                // the new page has come, and the leaf is not yet over the old one
                if l.came == Some(true) && l.t < 0.5 {
                    (left, right) = (false, false);
                }
            }
            self.right(p, dx, right, rows);
            if k > 0.2 {
                // it comes to light from the wire on
                p.l.clip((!open).then(|| Rect::new(from, 0., g - from, 240.)));
                self.left(p, dx, left);
                p.l.clip(None);
            }
            if let Some(l) = &self.leafing {
                self.turning(p, g, l.t * l.t * (3. - 2. * l.t), l.ahead, rows);
            }
        }
        if c > 0. {
            cover::swing(p, g - 1., c, s, &self.owner);
        }
        if self.open <= 0. {
            lies(p, Tool::Crayon, (if p.left { 344. } else { 58. }, 158.), 0.5, self.tools.color);
        }
        if open {
            let left = p.left;
            if self.side == Side::Stamp {
                let up = 26. * self.lifted();
                let at = (205. + (self.at.0 - 32.) * 0.7, 36. + (self.at.1 - 4.) * 0.7);
                Tool::Stamp.held(p, at, 0, 0.12, up, 0.);
            } else {
                let tool = if self.tools.tool == Tool::Words { Tool::Pencil } else { self.tools.tool };
                lies(
                    p,
                    tool,
                    (if left { 116. } else { 318. }, 208.),
                    if left { 1.38 } else { -1.38 },
                    self.tools.color,
                );
            }
        }
        if self.leaf.is_some() {
            self.print.squares = rows != Rows::Lines;
            let date = self.heading(p);
            self.print.compose(p.t, &self.writer.editor, &date, self.keep.note.weather);
        }
        if self.side == Side::Stamp && self.rubber.is_empty() && !p.t.waits() {
            self.rubber = seal::rubber(p.t, names(p.words)[self.stamp], self.stamp);
        }
    }
    /// The book as it lies under the hand, with the wire at `g`: the picture to its left, the writing to its right
    fn halves(&mut self, p: &mut Pen, g: f32, rows: Rows) {
        print::stock(p, Rect::new(g - 272., 5., 544., 188.), g);
        let Some(l) = &self.leaf else { return };
        let (picture, ink) = (&l.picture, &l.ink);
        let still = |t: f32| (self.slide - t).abs() < 0.001;
        if g > 30. {
            let x = g - 298.;
            print::label(p, Rect::new(71. + x, 9., 178., 21.), &self.heading(p), kit::BLUE);
            p.l.sprite(&art::diary::SNAIL, 43. + x, 11., Rgba::WHITE, 0.);
            p.l.sprite(&art::diary::FLOWERS, 251. + x, 11., Rgba::WHITE, 0.);
            p.turned(320. + 2. * x, |p| {
                print::label(p, Rect::new(38. + x, 168., 62., 22.), p.tr("날씨", "Weather"), kit::BLUE);
                print::sky(p, 116. + x, 179., 36., self.keep.note.weather, self.ring);
            });
        }
        frame(p, if still(0.) { picture.below() } else { Rect::new(g - 254., 36., 232., 128.) }, true);
        if still(0.) && self.loose < 1. {
            let gone = kit::ease(self.loose) * 330.;
            for (at, lean, c) in LOOSE {
                lies(p, Tool::Crayon, (at.0 + gone, at.1), lean + gone * 0.02, tools::CRAYONS[c]);
            }
        }
        // the writing, as near as one looks at it
        let sheet = if still(1.) { ink.below() } else { Rect::new(g + 8., 4., 256., 192.) };
        let k = sheet.w / 256.;
        if k > 1.01 {
            kit::sheet_of(p, Rect::new(-2., -2., 324., 204.), kit::Stock::Cream, kit::Ruling::Plain, 0.);
        }
        let size = ruling((sheet.x + 8. * k, sheet.y + 25. * k), k, rows, 146.);
        let w = &mut self.writer.writing;
        (w.at, w.step, w.squares, w.size, w.font) = (size.at, size.step, size.squares, size.size, size.font);
        w.fit(p, &mut self.writer.editor);
        // back from the two rows over the keys
        w.top = w.top.min(self.writer.editor.rows().saturating_sub(w.high()));
        grid(p, w, rows, k);
        w.draw(
            p,
            &self.writer.editor,
            kit::INK,
            still(1.) && self.side == Side::Text && self.tools.tool == Tool::Words,
        );
        // beside the picture only the edge of this page is on the screen
        if g < 290. {
            let title = p.tr("오늘의 일기", "Today’s entry");
            p.t.label(p.l, Font::Body, Rect::new(g + 18., 7., 235., 19.), Align::Middle, kit::RED, title);
        }
        layers(p, 3, sheet, 256, 192);
        if still(1.) && blank_words(self) && self.tools.tool == Tool::Words && self.side == Side::Text {
            lies(p, Tool::Pencil, (232., 136.), 1.12, tools::BLACK);
        }
    }
    pub(super) fn below(&mut self, p: &mut Pen) {
        kit::mat(p, kit::Side::Bottom);
        let rows = rows(self.writer.editor.text(), p.words.tongue.script);
        if self.side == Side::Keys && self.leaf.is_some() {
            kit::paper(p, Rect::new(30., 0., 260., 54.), kit::Stock::Cream, kit::Ruling::Plain, 0.);
            let size = ruling((40., 4.), 1., rows, 46.);
            let w = &mut self.writer.writing;
            (w.at, w.step, w.squares, w.size, w.font) = (size.at, size.step, size.squares, 1., size.font);
            w.fit(p, &mut self.writer.editor);
            grid(p, w, rows, 1.);
            w.draw(p, &self.writer.editor, kit::INK, true);
            self.writer.draw_keys(p);
            let name = [p.tr("완료", "Done"), p.tr("그림", "Drawing"), p.tr("되돌리기", "Undo"), p.tr("더", "More")];
            self.buttons(p, name.map(Some));
        } else if self.leaf.is_some() && (self.open > 0. || !self.shut()) {
            let to = kit::ease(self.slide);
            let g = libm::roundf(298. - 274. * to);
            self.halves(p, g, rows);
            if self.side == Side::Stamp && self.slide >= 1. {
                Tool::Stamp.held(p, self.at, 0, 0.12, 30. * self.lifted(), 0.);
            }
        }
        let c = sin_cos(kit::ease(self.open) * core::f32::consts::PI).1;
        if c > 0. && (self.leaf.is_some() || self.shut()) {
            cover::near(p, c, kit::ease(self.name), &self.owner, self.side == Side::Name);
        }
        if self.side == Side::Name {
            self.owner.draw_keys(p);
        }
        if self.shut() {
            let keys = if self.side == Side::Name { p.tr("완료", "Done") } else { p.tr("이름", "Name") };
            let open = p.tr("열기", "Open");
            self.buttons(p, [Some(keys), None, None, (self.side == Side::Cover).then_some(open)]);
        } else if self.side != Side::Keys {
            if let Some(l) = &self.leaf {
                let e = if self.side == Side::Picture { &l.picture } else { &l.ink };
                let undo = e.canvas.has_undo() || self.side != Side::Picture && self.writer.editor.can_undo();
                self.tools.draw(p, e.zoom(), undo);
            } else {
                self.tray.draw(p);
            }
        }
        if let Some(d) = self.calendar {
            self.month(p, d);
        }
        if let Some((_, s)) = &mut self.menu {
            s.draw(p)
        }
        let notice = if self.unkept() {
            Some(p.tr("저장하지 못함", "Not saved"))
        } else if self.error == Some(Error::NoMemory) {
            Some(p.tr("메모리 부족", "Not enough memory"))
        } else if self.error.is_some() {
            Some(p.tr("열 수 없음", "Can't open"))
        } else if self.waited > 0.6 {
            Some(p.tr("읽는 중", "Loading"))
        } else {
            None
        };
        if let Some(s) = notice {
            kit::label(p, (160., 100.), 280., s, -0.02);
        }
    }
    fn buttons(&mut self, p: &mut Pen, names: [Option<&'static str>; 4]) {
        self.tray.draw(p);
        // as they always lie, unless a name has no room there
        self.row = BUTTONS;
        if names.iter().flatten().any(|s| p.t.width(Font::Small, s) as f32 + 18. > BUTTONS[0].w) {
            let wishes = [0, 1, 2, 3].map(|i| (names[i].unwrap_or(""), if names[i].is_some() { 64. } else { 48. }));
            let row = kit::beside(p.t, Rect::new(40., 206., 278., 28.), &wishes);
            self.row.copy_from_slice(&row);
        }
        if p.from_right() {
            self.row = self.row.map(|r| r.turned(358.))
        }
        for (i, (rect, name)) in self.row.iter().zip(names).enumerate() {
            if let Some(s) = name {
                kit::button(p, *rect, s, self.press.feel(i));
            }
        }
    }
}
