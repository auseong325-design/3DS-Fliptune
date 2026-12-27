// SPDX-License-Identifier: GPL-3.0-only
//! How a picture was made: above it is drawn once more, stroke by stroke, below lies the strip of all its colours. The pen on the
//! strip goes to any moment.
use super::{
    canvas::{ink, Canvas, PAINT},
    easel::Easel,
    gif::{self, How},
    tools::{shown, Tool},
    trail::{Event, Replay, Told},
};
use crate::kit::{self, Bar, Did, Hand, Noise, Press, Sound};
use alloc::{sync::Arc, vec::Vec};
use ft_base::{room, Error, Res};
use ft_draw::{Align, Font, Rect, Upload};
use ft_view::{input::Phase, model::Shelf, scene::Moment, Input, Intent, Keys};

const STRIP: Rect = Rect::new(16.0, 40.0, 288.0, 58.0);
const BAND: Rect = Rect::new(26.0, 44.0, 268.0, 50.0);
const PACES: [Rect; 4] = [
    Rect::new(16.0, 112.0, 64.0, kit::HIGH),
    Rect::new(82.0, 112.0, 64.0, kit::HIGH),
    Rect::new(148.0, 112.0, 64.0, kit::HIGH),
    Rect::new(214.0, 112.0, 88.0, kit::HIGH),
];
const PLAY: Rect = Rect::new(16.0, 152.0, 88.0, kit::HIGH);
const GIF: Rect = Rect::new(110.0, 152.0, 64.0, kit::HIGH);
const SLIP: Rect = Rect::new(184.0, 154.0, 118.0, 24.0);
/// The song that played when the picture was begun
const SONG: Rect = Rect::new(60.0, 6.0, 200.0, 26.0);
const WITH_SONG: usize = 3;
/// Samples of the pen that are drawn in one frame at most
const COST: u32 = 90;

#[derive(Clone, Copy, PartialEq)]
enum On {
    Pace(usize),
    Play,
    Gif,
    Band,
    Song,
}
/// A part of the strip: from, to (0 to 1), colour, how wide the pen was
struct Swatch(f32, f32, u16, f32);

pub struct Making {
    trail: Arc<Vec<u8>>,
    told: Told,
    easel: Easel,
    replay: Replay,
    /// 0 to 1, and what is drawn
    at: f32,
    /// 1: the tool lies beside the board.
    rests: f32,
    plays: bool,
    pace: kit::Chosen<usize>,
    which: usize,
    strip: Vec<Swatch>,
    press: Press<On>,
    pub bar: Bar,
    gif: Option<Arc<gif::State>>,
    /// Its song in the library, and the name
    song: Option<(u32, alloc::string::String)>,
    seen: Option<How>,
    size: (usize, usize, u8),
}
impl Making {
    /// `page`: the first of three pictures for its sheet
    pub fn new(from: &Canvas, page: u16, song: Option<(u32, alloc::string::String)>) -> Res<Making> {
        let trail = room::copy(from.trail(super::trail::FILE))?;
        let told = Replay::look(&trail).ok_or(Error::Missing)?;
        let paper = gif::paper_of(&trail);
        let canvas = Canvas::to_follow(from.w, from.h, paper)?;
        Ok(Making {
            strip: strip(&trail, told.cost),
            told,
            easel: Easel::new(canvas, page),
            replay: Replay::from(0),
            at: 0.0,
            rests: 0.0,
            plays: true,
            pace: kit::Chosen::new(Some(1)),
            which: 1,
            press: Press::default(),
            bar: Bar::default(),
            gif: None,
            song,
            seen: None,
            size: (from.w, from.h, paper),
            trail: Arc::new(trail),
        })
    }
    /// Seconds from beginning to end. Long ones are told in short: nobody watches for an hour.
    fn long(&self, m: &Moment) -> f32 {
        let own = self.told.cost as f32 / 60.0;
        let own = if own > 10.0 { 10.0 + (own - 10.0) / 6.0 } else { own }.clamp(3.0, 45.0);
        match self.which {
            0 => own * 2.5,
            2 => own * 0.4,
            WITH_SONG => {
                // the last stroke is drawn four seconds before the song is over
                let n = m.model.now();
                let left = n.len_ms.saturating_sub(n.ms) as f32 / 1000.0 - 4.0;
                left.max(1.0) / (1.0 - self.at).max(0.001)
            }
            _ => own,
        }
    }
    fn go_to(&mut self, at: f32) -> bool {
        let was = core::mem::replace(&mut self.at, at.clamp(0.0, 1.0));
        was != self.at
    }
    fn button(&mut self, on: On, m: &Moment, out: &mut Vec<Intent>) {
        match on {
            On::Play => {
                if self.at >= 1.0 {
                    self.at = 0.0;
                    self.plays = true;
                } else {
                    self.plays = !self.plays;
                }
            }
            On::Pace(WITH_SONG) if m.model.now().len_ms == 0 => {}
            On::Pace(i) => {
                self.which = i;
                self.pace.set(Some(i));
                if self.at >= 1.0 || i == WITH_SONG {
                    self.at = 0.0;
                }
                self.plays = true;
            }
            On::Gif => {
                if !matches!(self.seen, Some(How::Part(_))) {
                    let (w, h, paper) = self.size;
                    self.gif = Some(gif::export(out, self.trail.clone(), w, h, paper));
                }
            }
            On::Song => out.extend(self.song.as_ref().map(|s| Intent::Play(Shelf::Songs, s.0))),
            On::Band => {}
        }
    }
    /// The way back is `bar.back`.
    pub fn step(&mut self, m: &Moment, i: &Input, hand: &Hand, noise: &mut Noise, out: &mut Vec<Intent>) -> bool {
        let song = self.song.is_some();
        let did = self.press.step(&hand.finger, |(x, y)| {
            let pace = (0..4).find(|&i| PACES[i].has(x, y)).map(On::Pace);
            let rest = [(On::Play, PLAY), (On::Gif, GIF), (On::Band, STRIP)];
            let song = (song && SONG.has(x, y)).then_some(On::Song);
            pace.or(rest.into_iter().find(|r| r.1.has(x, y)).map(|r| r.0)).or(song)
        });
        let mut draw = self.press.moves(m.dt) | self.pace.moves(m.dt) | (did != Did::Nothing);
        match did {
            Did::Down(On::Band) => {}
            Did::Down(_) => noise.make(m, i, out, Sound::Rubber),
            Did::Tap(on) => self.button(on, m, out),
            _ => {}
        }
        let k = &hand.keys;
        if k.down.has(Keys::A) {
            self.press.push(On::Play);
            self.button(On::Play, m, out);
            draw = true;
        }
        if k.down.has(Keys::UP | Keys::DOWN) {
            let to = if k.down.has(Keys::UP) { self.which + 1 } else { self.which.wrapping_sub(1) };
            if to < 4 {
                self.button(On::Pace(to), m, out);
                draw = true;
            }
        }
        let f = &hand.finger;
        if self.press.held() == Some(On::Band) && f.phase != Phase::Up {
            self.plays = false;
            draw |= self.go_to((f.at.0 - BAND.x) / BAND.w);
        }
        if k.again.has(Keys::LEFT | Keys::RIGHT) {
            self.plays = false;
            let to = if k.again.has(Keys::RIGHT) { 0.02 } else { -0.02 };
            draw |= self.go_to(self.at + to);
        }
        if self.plays {
            let to = self.at + m.dt / self.long(m);
            // the music waits: so does the pencil
            if self.which != WITH_SONG || m.model.now().state == ft_view::model::Playing::Yes {
                draw |= self.go_to(to);
            }
            self.plays = self.at < 1.0;
        }
        draw |= self.follow();
        // the last tool is put down when everything is drawn
        draw |= kit::toward(&mut self.rests, (self.at >= 1.0) as u8 as f32, m.dt, 0.3);
        if let Some(g) = &self.gif {
            let now = Some(g.told());
            draw |= now != self.seen;
            self.seen = now;
        }
        draw | self.bar.step(m, hand, out)
    }
    fn follow(&mut self) -> bool {
        let to = (self.at * self.told.cost as f32) as u32;
        if to < self.replay.cost && self.at < 1.0 {
            self.replay = Replay::from(0);
            self.easel.canvas.clear();
        }
        let done = self.replay.cost >= to && self.at < 1.0 || self.replay.is_over(&self.trail);
        if done && !self.easel.canvas.is_behind() {
            return false;
        }
        let left = if self.at < 1.0 { to.saturating_sub(self.replay.cost) } else { COST };
        self.easel.canvas.follow(&mut self.replay, &self.trail, left.clamp(1, COST));
        true
    }
    /// The page goes. A GIF that is being made is not finished without it.
    pub fn leave(&mut self, out: &mut Vec<Upload>) {
        if let Some(g) = &self.gif {
            g.stopped.store(1, core::sync::atomic::Ordering::Relaxed);
        }
        self.easel.leave(out);
    }
    pub fn uploads(&mut self, out: &mut Vec<Upload>) -> bool {
        self.easel.uploads(out)
    }
    pub fn may_dim(&self) -> bool {
        !self.plays && !matches!(self.seen, Some(How::Part(_)))
    }
    pub fn top(&self, p: &mut kit::Pen, depth: u8, left: bool) {
        kit::mat(p, kit::Side::Top);
        self.easel.draw_above(p, depth, |_, _| {});
        let r = &self.replay;
        if r.cost > 0 {
            let c = &self.easel.canvas;
            let on = |v: i32, most: usize| (v as f32 / 16.0).clamp(-10.0, most as f32 + 10.0);
            let up = if r.down { 0.0 } else { 3.0 };
            let at = (on(r.place.0, c.w), on(r.place.1, c.h) - up);
            self.easel.tool_above(p, (Tool::of(r.pen.ink), r.pen.color), at, 1.0 - self.rests, left, depth);
        }
    }
    pub fn bottom(&mut self, p: &mut kit::Pen) {
        kit::mat(p, kit::Side::Bottom);
        if let Some((_, name)) = &self.song {
            let down = self.press.feel(On::Song).t;
            kit::label(p, (160.0, 19.0 + down), 200.0, name, -0.012);
        }
        kit::paper(p, STRIP, kit::Stock::White, kit::Ruling::Plain, 0.0);
        let y = BAND.y + BAND.h / 2.0;
        for s in &self.strip {
            let (x0, x1) = (libm::roundf(s.0 * BAND.w), libm::roundf(s.1 * BAND.w));
            let r = Rect::new(BAND.x + x0, y - s.3 / 2.0, (x1 - x0).max(1.0), s.3);
            // what is not drawn yet is pale
            let done = ((self.at * BAND.w - x0) / r.w).clamp(0.0, 1.0);
            let c = shown(s.2);
            p.l.rect(r, c.fade(0.3), 0.0);
            p.l.rect(Rect { w: r.w * done, ..r }, c, 0.0);
        }
        let x = BAND.x + self.at * BAND.w;
        kit::stroke(p, (x, STRIP.y + 3.0), (x, STRIP.y + STRIP.h - 3.0), 5, 1.0, kit::RED);
        let names = [
            p.tr("천천히", "Slow"),
            p.tr("보통", "Normal"), // tr: as fast as it was drawn
            p.tr("빠르게", "Fast"),
            p.tr("곡 길이로", "Song length"), // tr: the drawing takes as long as the song
        ];
        for (i, n) in names.into_iter().enumerate() {
            kit::button_with(p, PACES[i], n, self.press.feel(On::Pace(i)), self.pace.round(i));
        }
        let play = match (self.plays, self.at >= 1.0) {
            (true, _) => p.tr("멈추기", "Pause"),
            (_, true) => p.tr("다시 보기", "Replay"),
            // tr: key: shows the drawing being made from here on
            _ => p.tr("이어 보기", "Continue"),
        };
        kit::button(p, PLAY, play, self.press.feel(On::Play));
        kit::button(p, GIF, "GIF", self.press.feel(On::Gif));
        if let Some(how) = &self.seen {
            self.slip(p, how);
        }
        self.bar.draw(p);
    }
    /// The slip of paper beside the key: how far the file is, then its name
    fn slip(&self, p: &mut kit::Pen, how: &How) {
        kit::paper(p, SLIP, kit::Stock::White, kit::Ruling::Plain, 0.0);
        let (x, y) = (SLIP.x + 8.0, SLIP.y + SLIP.h / 2.0);
        let no = p.tr("카드에 쓸 수 없음", "Can't write to the card");
        let mut say = |s: &str, c| {
            let f = if p.t.width(p.font(), s) as f32 <= SLIP.w - 8.0 { p.font() } else { Font::Body };
            p.t.label(p.l, f, SLIP, Align::Middle, c, s);
        };
        match how {
            How::Part(t) => {
                let long = SLIP.w - 16.0;
                kit::stroke(p, (x, y), (x + long, y), 9, 1.0, kit::PENCIL.fade(0.3));
                kit::stroke(p, (x, y), (x + long * t.max(0.02), y), 9, 1.0, kit::PENCIL);
            }
            How::Done(n) => say(&gif::name(*n), kit::INK),
            How::Failed => say(no, kit::RED),
        }
    }
}
/// The strip: strokes one after another, those that are too short for a point go into the one before
fn strip(trail: &[u8], cost: u32) -> Vec<Swatch> {
    let mut r = Replay::from(0);
    let mut out: Vec<Swatch> = Vec::new();
    let least = 1.5 / BAND.w;
    let (mut from, mut pen) = (0.0, None);
    let close = |out: &mut Vec<Swatch>, from: f32, to: f32, pen: Option<(u16, f32)>| {
        let Some((c, wide)) = pen else { return };
        match out.last_mut() {
            Some(l) if to - from < least || l.2 == c && l.3 == wide => l.1 = to,
            _ => out.push(Swatch(from, to, c, wide)),
        }
    };
    while let Some(e) = r.next(trail) {
        let now = r.cost as f32 / cost.max(1) as f32;
        let next = match e {
            Event::Down(p, ..) | Event::Shape(p, ..) if p.ink == ink::ERASER => Some((PAINT | 0x6f7b, 6.0)),
            Event::Down(p, ..) | Event::Shape(p, ..) => Some((p.color | PAINT, p.size as f32)),
            Event::Fill(_, _, c) => Some((c | PAINT, 46.0)),
            _ => None,
        };
        if let Some((c, wide)) = next {
            close(&mut out, from, now, pen);
            (from, pen) = (now, Some((c, (wide * 1.2).clamp(5.0, 46.0))));
        }
    }
    close(&mut out, from, 1.0, pen);
    if let Some(f) = out.first_mut() {
        f.0 = 0.0;
    }
    out
}
