// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::art::voice as a;
use ft_draw::{Align, Rgba};
pub(super) fn slot(i: usize, count: usize) -> Rect {
    let rows = count.div_ceil(2) as f32;
    let y = 83. - rows * 24.5 + (i / 2) as f32 * 49.;
    Rect::new(45. + (i % 2) as f32 * 118., y, 112., 49.)
}
fn time(frames: usize, rate: usize) -> String {
    let s = frames / rate;
    format!("{}:{:02}.{}", s / 60, s % 60, (frames % rate) * 10 / rate)
}
fn tape(p: &mut Pen, n: &Note, x: f32, y: f32, angle: f32, scale: f32) {
    p.l.turned(&a::TAPE, x, y, angle, scale, Rgba::WHITE, 0.);
    let on = kit::Askew::new((x, y), angle);
    let tone = [0xb83d23, 0x246e88, 0x869239][made::id(n) as usize % 3];
    let r = Rect::new(-37. * scale, -25. * scale, 73. * scale, 3. * scale);
    p.l.card(ft_draw::Tex::NONE, on.corners(r), [(0., 0.); 4], Rgba::hex(tone), [0.; 4]);
    p.hand_on_to(0.6, on.at(-34. * scale, -25. * scale), angle, 67. * scale, kit::BLUE, &name(n));
}
fn text(p: &mut Pen, r: Rect, s: &str, c: Rgba) {
    let font = if p.large { p.t.fitting(Font::Body, r.w, s) } else { Font::Small };
    // `label` takes a little of the rim
    let line = kit::fitting(p.t, font, s, r.w + Type::RIM);
    p.t.label(p.l, font, r, Align::Middle, c, &line);
}
impl Deck {
    fn display(&self, p: &Pen) -> String {
        if let Some(w) = self.writing.as_ref().filter(|_| self.copying) {
            return format!("{}%", w.percent);
        }
        if !self.developing && self.cut.fx != Effect::Plain {
            return self.cut.fx.name(p.words).into();
        }
        let Some(bytes) = self.free else {
            return if self.developing { "--:--".into() } else { time(self.at, self.rate()) };
        };
        let used = if self.developing { self.live.frames + self.filled } else { 0 };
        remaining(bytes, self.pcm, used, p.words)
    }
    fn message(&self, p: &Pen) -> Option<&'static str> {
        Some(match self.error {
            Some(Error::Full) => p.tr("카드 가득 참", "Card full"),
            Some(Error::Short) => p.tr("너무 짧음", "Too short"),
            Some(Error::NoMemory) => p.tr("메모리 부족", "Not enough memory"),
            // tr: a recording cannot be longer
            Some(Error::TooBig) => p.tr("테이프 끝", "End of tape"),
            // tr: the recording was broken off
            Some(Error::Stopped) => p.tr("중단", "Stopped"),
            Some(Error::Bad("mic")) => p.tr("마이크 끊김", "Mic stopped"),
            Some(Error::Bad("queue")) => p.tr("카드 지연", "Card too slow"),
            // tr: the recording cannot be read
            Some(Error::Bad(_)) => p.tr("읽을 수 없음", "Bad tape"),
            Some(_) => p.tr("카드 확인", "Check card"),
            _ if self.copying => p.tr("복사 중", "Copying"),
            _ if self.busy() && !self.rec() => p.tr("쓰는 중", "Writing"),
            _ if self.scan.is_some() || self.read.is_some() => p.tr("읽는 중", "Loading"),
            _ => return None,
        })
    }
    pub fn above(&self, p: &mut Pen) {
        kit::mat(p, kit::Side::Top);
        p.l.sprite(&a::STAND, 28., 38., Rgba::WHITE, 2.1);
        let head = kit::Askew::new((74., 50.), -0.125);
        p.l.turned(&a::MIC, 74., 50., -0.125, 1., Rgba::WHITE, 0.);
        if self.rec() {
            let (x, y) = head.at(-5.5, -3.);
            p.l.sprite(&a::AIR, x - 6., y - 6., Rgba::WHITE, 0.);
        }
        self.rack(p);
        self.plotter(p);
    }
    fn rack(&self, p: &mut Pen) {
        let angle = -0.042;
        let rack = kit::Askew::new((266., 62.), angle);
        p.l.turned(&a::RACK, 266., 62., angle, 1., Rgba::WHITE, 1.1);
        let first = self.index.saturating_sub(2).min(self.notes.len().saturating_sub(6));
        for (i, n) in self.notes.iter().skip(first).take(6).enumerate() {
            let raised = self.index == first + i && !self.developing;
            let (x, y) = rack.at(43. + i as f32 * 12., if raised { -20. } else { -14. });
            p.l.turned(&a::SPINE, x, y, angle, 1., Rgba::WHITE, 1.1);
            let colour = [0xb83d23, 0x246e88, 0x869239][made::id(n) as usize % 3];
            p.l.rect(Rect::new(x - 5., y - 14., 8., 5.), Rgba::hex(colour), 1.1);
        }
        let (x, y) = rack.at(59., 37.);
        let count = if self.notes.is_empty() || self.developing {
            format!("{}", self.notes.len())
        } else {
            format!("{}/{}", self.index + 1, self.notes.len())
        };
        let count = if p.t.width(Font::Small, &count) > 56 { format!("#{}", self.index + 1) } else { count };
        let w = p.t.width(Font::Small, &count) as f32;
        p.write(Font::Small, (x - w * 0.5, y - 6.), 0., kit::INK, &count);

        let note = self.note().filter(|_| !self.developing);
        let label = kit::Askew::new((221., 54.), -0.008);

        let msg = self.message(p);
        let title = if self.rec() {
            p.tr("녹음 중", "Recording").into()
        } else if let Some(n) = note {
            if n.from.starts_with("voice:") || n.date.year == 0 {
                name(n)
            } else {
                let t = name(n);
                if t.contains('·') {
                    t
                } else {
                    format!("{}.{}", n.date.year, t)
                }
            }
        } else {
            // tr: nothing has been recorded
            msg.unwrap_or(p.tr("빈 테이프", "Blank tape")).into()
        };
        let title_ink = if self.rec() || note.is_none() && self.error.is_some() { kit::RED } else { kit::BLUE };
        // Do not round a timestamp down to an ellipsis at the large type size.
        let generated = note.is_some_and(|n| n.date.year != 0 && !n.from.starts_with("voice:"));
        let size = if generated { 1.12 } else { p.size().max(1.12) };
        p.hand_on_to(size, label.at(-67., -34.), -0.017, 132., title_ink, &title);
        p.turn(2. * 221.);
        if let Some(n) = note {
            let d = n.date;
            let auto = generated && !title.contains('·');
            let quality = self.file.as_ref().map_or("", |f| quality(f.layout.format == Format::Pcm, p.words));
            let date = if d.year == 0 { String::new() } else { format!("{}.{:02}.{:02}", d.year, d.month, d.day) };
            if auto && !n.song.title.is_empty() {
                p.write(Font::Small, label.at(-65., -7.), 0., kit::INK, quality);
            } else if auto {
                p.write(Font::Small, label.at(-65., -7.), 0., kit::INK, &time(self.cut.frames(), self.rate()));
            } else {
                p.write(Font::Small, label.at(-65., -7.), 0., kit::RED, &date);
            }
            let when = format!("{:02}:{:02}", d.hour, d.min);
            if let Some(at) = n.at.filter(|_| n.pin == Pin::Song) {
                let pin = format!("@{}:{:02}", at / 60000, at / 1000 % 60);
                let w = p.t.width(Font::Small, &pin) as f32;
                p.write(Font::Small, label.at(63. - w, -7.), 0., kit::BLUE, &pin);
            } else if d.year != 0 && n.from.starts_with("voice:") {
                p.write(Font::Small, label.at(25., -7.), 0., kit::INK, &when);
            } else if !auto && d.year != 0 && !n.song.title.is_empty() {
                // A same-minute serial already has the time in its heading.
                let w = p.t.width(Font::Small, quality) as f32;
                p.write(Font::Small, label.at(63. - w, -7.), 0., kit::INK, quality);
            }
        } else if self.developing {
            let elapsed = time(self.live.frames + self.filled, EAR_RATE as usize);
            p.write(Font::Body, label.at(-65., -9.), 0., kit::INK, &elapsed);
        } else {
            p.write(Font::Body, label.at(-65., -9.), 0., kit::INK, p.tr("마이크", "Microphone"));
        }
        let title = note.map(|n| n.song.title.as_str()).unwrap_or_else(|| p.m.model.now().title);
        if let Some(warning) = msg.filter(|_| note.is_some()) {
            p.write(Font::Body, label.at(-65., 15.), 0., kit::RED, warning);
        } else if !title.is_empty() {
            let (x, y) = label.at(-66., 14.);
            p.l.sprite(&a::SONG, x, y, Rgba::WHITE, 0.);
            p.hand_to(p.size(), label.at(-48., 13.), -0.012, 111., kit::INK, title);
        } else if let Some(n) = note {
            // tr: a recording of a voice
            let source = if n.place == Place::Dsi { "DSi" } else { p.tr("녹음", "Recording") };
            let q = self.file.as_ref().map_or("", |f| quality(f.layout.format == Format::Pcm, p.words));
            p.write(Font::Body, label.at(-65., 14.), 0., kit::INK, &format!("{source}  {q}"));
        }
        p.turn_back();
    }
    fn plotter(&self, p: &mut Pen) {
        let capture = self.developing;
        let strip = if capture { Some(&self.live) } else { self.file.as_ref().map(|f| &f.strip) };
        let rate = if capture { EAR_RATE as usize } else { self.rate() };
        for i in 0..17 {
            p.l.sprite(&a::BED, 30. + 20. * i as f32, 132., Rgba::WHITE, 1.);
        }
        let start = match strip {
            Some(_) if !capture => 39.,
            Some(s) => (295. - s.levels.len() as f32).max(39.),
            None => 295.,
        };
        if start > 40. {
            p.l.sprite(&a::VU, 45., 144., Rgba::WHITE, 0.85);
            // The dial is logarithmic. Its end stops are minus 20 and plus 3 dB.
            let level = if self.rec() {
                let stops = [2320, 7340, 10360, 13040, 16420, 20680, 23200, 26030, 32768];
                let mut i = 0;
                while i < 7 && self.level > stops[i + 1] {
                    i += 1;
                }
                let f = self.level.saturating_sub(stops[i]) as f32 / (stops[i + 1] - stops[i]) as f32;
                (i as f32 + f) * 0.125
            } else {
                0.
            };
            p.l.turned(&a::POINTER, 121., 209., -0.91 + 1.79 * level, 1., Rgba::WHITE, 0.8);
        }
        kit::sheet_of(p, Rect::new(start - 6., 141., 378. - start, 85.), kit::Stock::Cream, kit::Ruling::Plain, 0.);
        let chart = Rgba([87, 139, 161, 64]);
        let shift = if capture { (self.live.frames / 512) % 16 } else { 0 };
        for j in 0..=20 {
            let x = 359. - (j * 16 + shift) as f32;
            if x >= start {
                p.l.rect(Rect::new(x, 149., 1., 51.), chart, 0.);
                for y in [144., 221.] {
                    p.l.rect(Rect::new(x, y, 3., 2.), kit::PENCIL, 0.);
                }
            }
        }
        for j in 0..=6 {
            p.l.rect(
                Rect::new(start, 150. + j as f32 * 8., 360. - start, 1.),
                if j == 3 { kit::FAINT } else { chart },
                0.,
            );
        }
        let mut pen_y = if capture { 174. } else { 211. };
        if let Some(s) = strip {
            let left = 39. + 320. * self.ratio(self.cut.first);
            let right = 39. + 320. * self.ratio(self.cut.last);
            let height = 24. / s.peak.max(3000) as f32;
            let pitch = 320. / s.levels.len().max(1) as f32;
            for (j, &v) in s.levels.iter().enumerate() {
                let x = if capture { 359. - (s.levels.len() - j) as f32 } else { 39. + pitch * j as f32 };
                let h = height * v as f32;
                let selected = capture || (x >= left && x <= right);
                p.l.rect(
                    Rect::new(x, 174. - h, if capture { 1. } else { pitch }, h * 2. + 1.),
                    if selected { kit::BLUE } else { kit::FAINT },
                    0.,
                );
            }
            if capture {
                pen_y -= s.levels.last().copied().unwrap_or(0) as f32 * height;
            } else {
                let head = 39. + 320. * self.ratio(self.at);
                p.l.rect(Rect::new(head, 147., 1., 54.), kit::RED, 0.);
                let centre = if self.play.is_some() { self.at } else { self.cut.frames() };
                for (x, v, c) in
                    [(45., self.cut.first, kit::BLUE), (166., centre, kit::INK), (275., self.cut.last, kit::RED)]
                {
                    p.write(Font::Body, (x, 204.), 0., c, &time(v, rate));
                }
            }
        }
        for x in [16., 367.] {
            p.l.sprite(&a::ROLLER, x, 132., Rgba::WHITE, 0.);
        }
        if !capture && self.file.is_some() {
            for (right, v) in [(false, self.cut.first), (true, self.cut.last)] {
                let x = 39. + 320. * self.ratio(v);
                p.l.rect(Rect::new(x, 147., 1., 54.), if right { kit::RED } else { kit::BLUE }, 0.);
                let clip = if right { &a::CLIP0 } else { &a::CLIP1 };
                p.l.sprite(clip, x - 13., if self.edge == Some(right) { 117. } else { 121. }, Rgba::WHITE, 0.);
            }
        }
        p.l.sprite(&a::PEN, if capture { 357. } else { 362. }, pen_y - 12., Rgba::WHITE, 0.);
    }
    fn ruler(&self, p: &mut Pen) {
        kit::paper(p, RULER, kit::Stock::Cream, kit::Ruling::Plain, 0.);
        for j in 0..=50 {
            let x = HEAD + WIDTH * j as f32 / 50.;
            let h = if j % 5 == 0 { 10. } else { 5. };
            p.l.rect(Rect::new(x, 7., 1., h), kit::FAINT, 0.);
        }
        if self.developing || self.file.is_none() {
            for i in 0..=10 {
                let x = HEAD + WIDTH * i as f32 / 10.;
                let s = format!("{}", i * 10);
                p.t.label(p.l, Font::Small, Rect::new(x - 12., 18., 25., 15.), Align::Middle, kit::PENCIL, &s);
            }
            return;
        }
        let (start, end) = (self.x(self.cut.first), self.x(self.cut.last));
        p.l.rect(Rect::new(start, 22., end - start, 3.), kit::BLUE, 0.);
        {
            p.l.rect(Rect::new(self.x(self.at), 17., 2., 14.), kit::RED, 0.);
            for (x, right, s) in [(start, false, &a::CLIP1), (end, true, &a::CLIP0)] {
                let chosen = self.edge == Some(right);
                p.l.sprite(s, x - 13., if chosen { 0. } else { 4. }, Rgba::WHITE, 0.);
                if chosen {
                    kit::circle(p, Rect::new(x - 13., 9., 26., 20.), 2, 1.)
                }
            }
        }
    }
    fn machine(&self, p: &mut Pen) {
        let off = if p.left { 90. } else { 0. };
        self.ruler(p);
        p.l.sprite(&a::CASE, off, 33., Rgba::WHITE, 0.);
        for x in [80., 146.] {
            p.l.turned(&a::HUB, off + x, 112., self.angle, 1., Rgba::WHITE, 0.)
        }
        p.l.sprite(&a::GLASS, off + 54., 86., Rgba::WHITE, 0.);
        let switch = match self.cut.fx {
            Effect::Slow => 37.,
            Effect::Fast => 101.,
            _ => 69.,
        };
        p.l.sprite(&a::SWITCH, off + switch - 13., 53., Rgba::WHITE, 0.);
        text(p, Rect::new(off + 131., 54., 72., 16.), &self.display(p), kit::INK);
        if self.rec() {
            for j in 0..12 {
                let c = if self.level as usize * 12 > j * 32768 {
                    if j < 9 {
                        0x85b66b
                    } else {
                        0xe04127
                    }
                } else {
                    0x343137
                };
                p.l.rect(Rect::new(off + 96. + j as f32 * 3., 111., 2., 6.), Rgba::hex(c), 0.);
            }
        }
        for (key, x, up, down) in [
            (Key::Rec, 17., &a::REC, &a::REC_DOWN),
            (Key::Play, 62., &a::PLAY, &a::PLAY_DOWN),
            (Key::Stop, 106., &a::STOP, &a::STOP_DOWN),
            (Key::Rew, 143., &a::REW, &a::REW_DOWN),
            (Key::Fwd, 177., &a::FWD, &a::FWD_DOWN),
        ] {
            let held =
                self.press.feel(key).down || key == Key::Rec && self.rec() || key == Key::Play && self.play.is_some();
            p.l.sprite(if held { down } else { up }, off + x, 145., Rgba::WHITE, 0.);
        }
        let x = if p.left { 48. } else { 271. };
        let y = 40. + 2. * self.press.feel(Key::Deck).t;
        p.l.sprite(&a::BOX, x - 45., y, Rgba::WHITE, 0.);
        // tr: key: all recordings
        text(p, Rect::new(x - 30., y + 17., 60., 22.), p.tr("테이프", "Tapes"), kit::INK);
        p.l.sprite(&a::SELECTOR, x - 44., 111., Rgba::WHITE, 0.);
        let printed = Rgba::hex(0xf2ead6);
        text(p, Rect::new(x - 35., 117., 70., 16.), quality(self.pcm, p.words), printed);
        p.l.sprite(&a::SWITCH, x - 13. + if self.pcm { 22. } else { -22. }, 133., Rgba::WHITE, 0.);
    }
    fn wallet(&self, p: &mut Pen) {
        let count = self.visible();
        let rows = count.div_ceil(2).max(1);
        let height = 49. * rows as f32 + 18.;
        let y = 83. - height * 0.5;
        for x in [41., 159.] {
            p.l.nine(&a::WALLET, Rect::new(x, y, 120., height), Rgba::WHITE, 0.);
        }
        for j in 0..rows {
            p.l.sprite(&a::HINGE, 151., y + 16. + j as f32 * 49., Rgba::WHITE, 0.);
        }
        for i in 0..count {
            let k = self.index / 6 * 6 + i;
            let (x, y) = slot(i, count).middle();
            let held = self.press.feel(Key::Tape(k)).down;
            let rise = if k == self.index && !held { 2. } else { 0. };
            let (x, y) = (x + [0., 2., -3., -1., 3., 1.][i], y - rise);
            let tilt = [-0.035, 0.027, 0.016, -0.046, -0.021, 0.038][i];
            tape(p, &self.notes[k], x, y, tilt, 0.86);
            if k == self.index {
                kit::circle_with(p, Rect::new(x - 41., y - 23., 82., 46.), 2, 1., Rgba::hex(0xf2d99a));
            }
        }
        if count == 0 {
            kit::label(p, (160., 83.), 158., p.tr("녹음 없음", "No recordings"), -0.022);
        }
        if let Some(n) = self.note() {
            let name = name(n);
            if p.t.width(p.font(), &name) > 177 {
                let lines = ft_view::build::even(p.t, Font::Pen, &name, 192., 2);
                let tag = Rect::new(10., 165., 207., 40.);
                kit::paper(p, tag, kit::Stock::Cream, kit::Ruling::Plain, 0.);
                for (j, r) in lines.iter().enumerate() {
                    p.hand_on((17., 165. + j as f32 * 18.), -0.007, 192., kit::BLUE, &name[r.clone()]);
                }
            } else {
                kit::label(p, (114., 185.), 207., &name, -0.013);
            }
        }
    }
    pub fn below(&mut self, p: &mut Pen) {
        kit::mat(p, kit::Side::Bottom);
        if let Some(t) = &self.typing {
            kit::paper(p, Rect::new(7., 6., 233., 42.), kit::Stock::Cream, kit::Ruling::Plain, 0.);
            p.hand_on((16., 13.), 0., 216., kit::BLUE, t.editor.text());
            kit::button(p, DONE, p.tr("완료", "Done"), self.press.feel(Key::Done));
            t.board.draw(p);
            if let Some(&at) = t.board.places().get(t.at) {
                kit::circle(p, at, 4, 1.);
            }
        } else {
            if self.shelf {
                self.wallet(p);
            } else {
                self.machine(p)
            }
            // tr(Recorder): key: from the shelf back to the recorder
            let more = if self.shelf { p.tr("녹음기", "Recorder") } else { p.tr("더", "More") };
            kit::button(p, self.more(), more, self.press.feel(if self.shelf { Key::Deck } else { Key::More }));
        }
        self.bar.draw(p);
        if let Some((_, s)) = &mut self.sheet {
            s.draw(p)
        }
    }
}
