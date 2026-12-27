// SPDX-License-Identifier: GPL-3.0-only
//! The lower screen: the paper out of the case, unfolded. Its two sides, a line for every song with a grip to move it, and at its
//! foot the tape itself with what is still free on it.
use super::songs::{sides, Place, Songs};
use crate::{
    kit::{self, Chosen, Finger, Pen, Ruling, Stock},
    spread::Roll,
};
use alloc::{format, string::String, vec::Vec};
use ft_draw::{Align, Blend, Font, Rect, Rgba};
use ft_drawer::tape::Kind;
use ft_view::{input::Phase, scene::Moment, Setting};

pub const CARD: Rect = Rect::new(8.0, 5.0, 304.0, 164.0);
/// The songs, between the two sides and the tape: five whole lines, or four with large letters
pub const LIST: Rect = Rect::new(8.0, 32.0, 304.0, 120.0);
const SIDES: [Rect; 2] = [Rect::new(14.0, 5.0, 60.0, 27.0), Rect::new(74.0, 5.0, 60.0, 27.0)];
/// Below the coloured stripes
const HEAD: (f32, f32) = (11.0, 21.0);
const GRIP: f32 = 38.0;
/// The tape: a whole side is so long; what does not fit goes on in red behind its end
const BAND: Rect = Rect::new(18.0, 157.0, 216.0, 8.0);
const RED_BAND: f32 = 20.0;
/// A pen may tremble so far before a song leaves its line
const SLACK: f32 = 4.0;
/// Printed on the card in the colours of the tape: black, blue, white, wine
pub const STRIPES: [[u32; 3]; 4] = [
    [0xC1392B, 0xE07B2E, 0xF0B43C],
    [0x1F4E79, 0x3E86B5, 0x9CCBDD],
    [0xD9607E, 0x6FA287, 0xE8C15A],
    [0x7C2440, 0xB5506B, 0xE2A79C],
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touched {
    Nothing,
    Side(bool),
    Row(usize),
    /// The tape at the foot
    Band,
}
/// What the hand has done with a song
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Did {
    Nothing,
    Lifted,
    /// It was laid down in another line, or put back where it was
    Laid {
        from: usize,
        to: usize,
    },
    Across(usize),
}
#[derive(Clone, Copy)]
struct Lift {
    row: usize,
    /// Where it lies now
    at: usize,
    pen: (f32, f32),
    /// From its upper edge to the pen
    hold: f32,
}
pub struct Inlay {
    pub roll: Roll,
    pub side: Chosen<bool>,
    /// The line that the buttons are on
    pub row: Option<usize>,
    grip: Option<usize>,
    lift: Option<Lift>,
    /// How far the others have made room, in points
    parted: Vec<f32>,
    /// One that was let go sinks into its line: how far it still has to go
    sinks: Option<(usize, f32)>,
    /// How much of the pencil line under the song that plays is drawn, and which one that is
    line: (Option<usize>, f32),
}
pub fn high(m: &Moment) -> f32 {
    if m.model.setting(Setting::Letters) == 1 {
        30.0
    } else {
        24.0
    }
}
/// The second of the side that lies under the pen
pub fn second(k: Kind, x: f32) -> f32 {
    ((x - BAND.x) / BAND.w).clamp(0.0, 1.0) * k.seconds() as f32
}
pub fn clock(secs: u32) -> String {
    match secs / 3600 {
        0 => format!("{}:{:02}", secs / 60, secs % 60),
        h => format!("{h}:{:02}:{:02}", secs / 60 % 60, secs % 60),
    }
}
impl Inlay {
    pub fn new(b: bool) -> Inlay {
        Inlay {
            roll: Roll::default(),
            side: Chosen::new(Some(b)),
            row: None,
            grip: None,
            lift: None,
            parted: Vec::new(),
            sinks: None,
            line: (None, 0.0),
        }
    }
    pub fn end(&self, m: &Moment, n: usize) -> f32 {
        (n as f32 * high(m) - LIST.h).max(0.0)
    }
    pub fn hit(&self, m: &Moment, s: &Songs, b: bool, (x, y): (f32, f32)) -> Touched {
        if let Some(i) = SIDES.iter().position(|r| r.has(x, y)) {
            return if i < sides(s.look.kind) { Touched::Side(i == 1) } else { Touched::Nothing };
        }
        let row = libm::floorf((y - LIST.y + self.roll.at) / high(m));
        if LIST.has(x, y) && row >= 0.0 && (row as usize) < s.count(b) {
            return Touched::Row(row as usize);
        }
        // narrower than a finger, so what lies around it belongs to it
        if Rect::new(BAND.x - 6.0, LIST.y + LIST.h, BAND.w + 12.0, 17.0).has(x, y) && s.seconds(b) > 0 {
            return Touched::Band;
        }
        Touched::Nothing
    }
    /// The buttons go to a line, and it is brought into sight.
    pub fn go(&mut self, m: &Moment, s: &Songs, b: bool, row: Option<usize>) {
        self.row = row.filter(|&r| r < s.count(b));
        if let Some(r) = self.row {
            let y = r as f32 * high(m);
            self.roll.see(y, y + high(m), LIST.h, self.end(m, s.count(b)));
        }
    }
    /// The other side or another tape: nothing of the old one stays.
    pub fn turn(&mut self) {
        (self.row, self.grip, self.lift, self.sinks, self.line) = (None, None, None, None, (None, 0.0));
        self.parted.clear();
        self.roll.go(0.0);
    }
    pub fn lifts(&self) -> bool {
        self.lift.is_some()
    }
    /// The pen on the grips and on the paper. True as second value while something moves
    pub fn step(&mut self, m: &Moment, f: &Finger, s: &Songs, b: bool, plays: Option<usize>) -> (Did, bool) {
        let (n, h) = (s.count(b), high(m));
        let end = self.end(m, n);
        let left = m.model.setting(Setting::LeftHand) == 1;
        let mut did = Did::Nothing;
        match f.phase {
            Phase::Down => {
                self.sinks = None;
                if let Touched::Row(r) = self.hit(m, s, b, f.at) {
                    let on = if left { f.at.0 < LIST.x + GRIP } else { f.at.0 > LIST.x + LIST.w - GRIP };
                    self.grip = on.then_some(r);
                    if !on {
                        self.roll.down(f.at.1);
                    }
                }
            }
            Phase::Held => {
                if let Some(r) = self.grip.filter(|_| f.far > SLACK && self.lift.is_none()) {
                    let hold = f.from.1 - (LIST.y + r as f32 * h - self.roll.at);
                    self.lift = Some(Lift { row: r, at: r, pen: f.at, hold });
                    did = Did::Lifted;
                } else if self.grip.is_none() && f.far > SLACK {
                    self.roll.hold(f.at.1, end);
                }
                if let Some(l) = &mut self.lift {
                    l.pen = f.at;
                    let y = f.at.1 - l.hold - LIST.y;
                    // near the edges the others go by
                    let push = (y + h - LIST.h).max(0.0) + y.min(0.0);
                    if f.at.1 > LIST.y {
                        self.roll.go((self.roll.at + push.clamp(-24.0, 24.0) * 8.0 * m.dt).clamp(0.0, end));
                    }
                    let to = libm::roundf((y + self.roll.at) / h).clamp(0.0, n.max(1) as f32 - 1.0);
                    l.at = to as usize;
                }
            }
            Phase::Up | Phase::None => {
                self.grip = None;
                self.roll.let_go(if f.far > SLACK { f.speed().1 } else { 0.0 });
                if let Some(l) = self.lift.take() {
                    self.parted.clear();
                    let over = |r: Rect| r.has(l.pen.0, l.pen.1);
                    if sides(s.look.kind) == 2 && over(SIDES[!b as usize]) {
                        did = Did::Across(l.row);
                    } else {
                        did = Did::Laid { from: l.row, to: l.at };
                        self.sinks = Some((l.at, l.pen.1 - l.hold - (LIST.y + l.at as f32 * h - self.roll.at)));
                    }
                }
            }
        }
        let mut moves = self.roll.step(m.dt, end) | self.side.moves(m.dt) | self.lift.is_some();
        if let Some(l) = &self.lift {
            self.parted.resize(n, 0.0);
            for (i, d) in self.parted.iter_mut().enumerate() {
                let to = match i {
                    _ if i > l.row && i <= l.at => -h,
                    _ if i < l.row && i >= l.at => h,
                    _ => 0.0,
                };
                *d += (to - *d) * (1.0 - libm::expf(-22.0 * m.dt));
            }
        }
        if let Some((_, y)) = &mut self.sinks {
            *y *= libm::expf(-18.0 * m.dt);
            if y.abs() < 0.5 {
                self.sinks = None;
            }
            moves = true;
        }
        if self.line.0 != plays {
            self.line = (plays, 0.0);
        }
        moves |= plays.is_some() && kit::toward(&mut self.line.1, 1.0, m.dt, kit::ROUND);
        (did, moves)
    }
    /// `down`: how far the paper still is below its place. `now`: seconds of this side that have been heard, while it plays
    pub fn draw(&self, p: &mut Pen, s: &Songs, b: bool, now: Option<f32>, failed: bool, down: f32) {
        let h = high(p.m);
        if down > 0.0 {
            // on its way: the empty paper
            kit::paper(p, CARD.moved(0.0, down), Stock::White, Ruling::Plain, 0.0);
            return self.print(p, s, down);
        }
        kit::paper(p, CARD, Stock::White, Ruling::Plain, 0.0);
        self.print(p, s, 0.0);
        self.head(p, s, b, failed);
        p.l.clip(Some(LIST));
        let n = s.count(b);
        for i in 0..(LIST.h / h) as usize + 2 {
            let y = LIST.y + (i as f32 + 1.0) * h - libm::roundf(self.roll.at % h) - 1.0;
            p.l.rect(Rect::new(CARD.x + 8.0, y, CARD.w - 16.0, 1.0), Rgba([120, 150, 180, 80]), 0.0);
        }
        let first = (self.roll.at / h).max(0.0) as usize;
        for i in first.saturating_sub(1)..(first + (LIST.h / h) as usize + 3).min(n) {
            let y = LIST.y + i as f32 * h - self.roll.at + self.parted.get(i).copied().unwrap_or(0.0);
            let lies = self.sinks.is_none_or(|k| k.0 != i) && self.lift.is_none_or(|l| l.row != i);
            if lies {
                self.song(p, s, b, i, libm::roundf(y));
            }
        }
        if let Some((i, off)) = self.sinks {
            self.strip(p, s, b, i, LIST.y + i as f32 * h - self.roll.at + off, (off.abs() / 6.0).min(1.0) * 4.0);
        }
        p.l.clip(None);
        self.tape(p, s, b, now);
        if let Some(l) = self.lift {
            // the names of the two sides stay in sight: one of them may be where it goes
            self.strip(p, s, b, l.row, (l.pen.1 - l.hold).max(LIST.y - 1.0), 5.0);
        }
    }
    fn print(&self, p: &mut Pen, s: &Songs, down: f32) {
        // the folds, and the print at the upper edge
        for (i, c) in STRIPES[s.look.color as usize % 4].into_iter().enumerate() {
            p.l.rect(Rect::new(CARD.x, CARD.y + down + 1.0 + 2.0 * i as f32, CARD.w, 2.0), Rgba::hex(c), 0.0);
        }
        for y in [LIST.y - 1.0, LIST.y + LIST.h] {
            p.l.rect(Rect::new(CARD.x, y + down, CARD.w, 1.0), Rgba([92, 78, 60, 60]), 0.0);
            p.l.rect(Rect::new(CARD.x, y + down + 1.0, CARD.w, 1.0), Rgba([255, 255, 255, 170]), 0.0);
        }
    }
    fn head(&self, p: &mut Pen, s: &Songs, b: bool, failed: bool) {
        let names = [p.tr("A면", "Side A"), p.tr("B면", "Side B")];
        let cd = sides(s.look.kind) == 1;
        // the other side waits for a song that is carried
        let aim = self.lift.filter(|l| !cd && SIDES[!b as usize].has(l.pen.0, l.pen.1));
        for i in 0..sides(s.look.kind) {
            let name = if cd { "CD" } else { names[i] };
            let r = Rect { y: HEAD.0, h: HEAD.1, ..SIDES[i] };
            let round = if aim.is_some() { (b != (i == 1)) as u8 as f32 } else { self.side.round(i == 1) };
            p.t.label(p.l, Font::Body, r, Align::Middle, if b == (i == 1) { kit::INK } else { kit::FAINT }, name);
            if round > 0.0 && !cd {
                let w = p.t.width(Font::Body, name) as f32 + 16.0;
                kit::circle(p, Rect::new(r.middle().0 - w / 2.0, r.y, w, 20.0), i as u32 + 1, round);
            }
        }
        let r = Rect::new(140.0, HEAD.0, CARD.x + CARD.w - 10.0 - 140.0, HEAD.1);
        if failed {
            // tr: it could not be saved on the memory card
            let s = p.tr("카드에 쓸 수 없음", "Can't write to the card");
            return p.t.label(p.l, Font::Body, r, Align::Right, kit::RED, s);
        }
        let used = format!("{} / {}", clock(s.seconds(b)), clock(s.look.kind.seconds()));
        p.t.label(p.l, Font::Body, r, Align::Right, kit::FAINT, &used);
    }
    /// A line on the paper
    fn song(&self, p: &mut Pen, s: &Songs, b: bool, i: usize, y: f32) {
        let h = high(p.m);
        let Some(track) = s.track(b, i) else { return };
        let (gone, over) = (s.place(b, i) == Place::Gone, s.before(b, i + 1) > s.look.kind.seconds());
        let ink = match () {
            _ if gone => kit::FAINT,
            _ if over => kit::RED,
            _ => kit::BLUE,
        };
        let grip = if p.left { 0.0 } else { CARD.w - GRIP };
        let x = CARD.x + if p.left { GRIP } else { 12.0 };
        let time = track.seconds.map_or(String::from("–:––"), clock);
        let size = p.size();
        let wide = p.t.width(Font::Pen, &time) as f32 * size;
        let end = CARD.x + CARD.w - if p.left { 12.0 } else { GRIP + 2.0 };
        let top = kit::line_in(p, y, h);
        p.turn(x + end);
        p.hand_to(size, (end - wide, top), 0.0, wide, ink, &time);
        let title = if track.title.is_empty() { ft_base::files::name(&track.path) } else { &track.title };
        let room = end - wide - 14.0 - x;
        p.hand_to(size, (x, top), 0.0, room, ink, title);
        let long = (p.t.width(Font::Pen, title) as f32 * size).min(room);
        if gone {
            kit::stroke(p, (x - 2.0, y + h * 0.52), (x + long + 2.0, y + h * 0.5), i as u32 + 3, 1.0, kit::PENCIL);
        }
        if self.line.0 == Some(i) {
            kit::stroke(p, (x, y + h - 4.0), (x + long, y + h - 4.5), i as u32, self.line.1, kit::RED);
        }
        if self.row == Some(i) {
            kit::circle(p, Rect::new(x - 5.0, y + 2.0, long + 10.0, h - 4.0), i as u32, 1.0);
        }
        p.turn_back();
        for k in 0..3 {
            let r = Rect::new(CARD.x + grip + 12.0, y + h / 2.0 - 4.0 + 3.0 * k as f32, 14.0, 1.0);
            p.l.rect(r, kit::FAINT, 0.0);
        }
    }
    /// A song in the hand: its line, cut out
    fn strip(&self, p: &mut Pen, s: &Songs, b: bool, i: usize, y: f32, high_up: f32) {
        let r = Rect::new(CARD.x + 2.0, libm::roundf(y), CARD.w - 4.0, high(p.m));
        kit::shadow(p, r, 1.0 + high_up);
        kit::sheet_of(p, r, Stock::White, Ruling::Plain, 0.0);
        self.song(p, s, b, i, r.y);
    }
    /// The side as a piece of tape, a white pencil stroke after every song
    fn tape(&self, p: &mut Pen, s: &Songs, b: bool, now: Option<f32>) {
        let side = s.look.kind.seconds() as f32;
        let (used, over) = (s.seconds(b), s.over(b));
        let place = |secs: f32| BAND.x + (secs / side).min(1.0) * BAND.w;
        // brown tape; of a CD the part that is written is a little darker than the empty one
        let (dark, bare) = match s.look.kind {
            Kind::Cd80 => (Rgba::hex(0x74839B), Rgba::hex(0xC3CAD3)),
            _ => (Rgba::hex(0x4A2C1E), Rgba::hex(0xA98C74)),
        };
        kit::shadow(p, BAND, 0.4);
        let mid = libm::roundf(place(used as f32));
        let shine = |p: &mut Pen, r: Rect, c: Rgba| {
            if r.w > 0.0 {
                p.l.rect(r, c, 0.0);
                p.l.rect(Rect::new(r.x, r.y + 2.0, r.w, 2.0), Rgba([255, 240, 225, 46]), 0.0);
                p.l.rect(Rect::new(r.x, r.y + r.h - 1.0, r.w, 1.0), Rgba([0, 0, 0, 60]), 0.0);
            }
        };
        shine(p, Rect::new(BAND.x, BAND.y, mid - BAND.x, BAND.h), dark);
        shine(p, Rect::new(mid, BAND.y, BAND.x + BAND.w - mid, BAND.h), bare);
        let (mut sum, mut last) = (0, BAND.x);
        for i in 0..s.count(b).min(200) {
            sum += s.track(b, i).and_then(|t| t.seconds).unwrap_or(0);
            let x = libm::roundf(place(sum as f32));
            // very short ones would paint the tape white
            if x < BAND.x + BAND.w && x >= last + 4.0 {
                last = x;
                p.l.rect(Rect::new(x - 1.0, BAND.y, 1.0, BAND.h), Rgba([245, 238, 226, 200]), 0.0);
            }
        }
        let end = BAND.x + BAND.w;
        if over > 0 {
            let w = libm::roundf((over as f32 / side * BAND.w).clamp(4.0, RED_BAND));
            shine(p, Rect::new(end + 1.0, BAND.y, w, BAND.h), kit::RED);
        }
        if let Some(now) = now {
            let x = libm::roundf(place(now));
            p.l.quad(
                ft_draw::Tex::NONE,
                Blend::Alpha,
                [(x - 3.0, BAND.y - 5.0), (x + 3.0, BAND.y - 5.0), (x, BAND.y + 1.0), (x, BAND.y + 1.0)],
                [(0.0, 0.0); 4],
                [kit::RED; 4],
                [0.0; 4],
            );
        }
        let (ink, left) = match over {
            0 => (kit::INK, clock(s.look.kind.seconds() - used)),
            _ => (kit::RED, format!("-{}", clock(over))),
        };
        let r = Rect::new(end, BAND.y - 5.0, CARD.x + CARD.w - 10.0 - end, 19.0);
        p.t.label(p.l, Font::Body, r, Align::Right, ink, &left);
    }
}
