// SPDX-License-Identifier: GPL-3.0-only
//! A print out of the video printer lies on the chosen tape: one picture of the film, from the place where it was left, or from
//! a little way in. A job takes it out of the file with the decoder that `Bench::lens` lends.
use super::{above, memo::Place, PAIRS};
use crate::{
    kit::{self, Askew, Pen},
    work::{Bench, Go, Job, Watch, Work, BUSY},
};
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use ft_base::{files, sync::Try, Error, Files, Res, Source};
use ft_draw::{tiled, Blend, Fill, Rect, Rgba, Tex, Upload};
use ft_video::{can::Limit, Film, Kind, Stereo};
use ft_view::{
    model::{Pair, Screen},
    work::{Lens, Shot},
    Intent,
};

/// The most points of a picture on the print, and the paper round it
const MOST: (f32, f32) = (120.0, 84.0);
const RIM: f32 = 5.0;
const ANGLE: f32 = 0.055;
/// Where its lower right corner lies on the upper screen, about
const CORNER: (f32, f32) = (388.0, 230.0);
const TEX: Tex = Tex::page(0);
const SIDE: u16 = 128;
/// So many prints are kept: enough to go up and down between a few tapes
const KEPT: usize = 8;
/// Milliseconds that a tape has to be the chosen one before its film is looked into
const CALM: u32 = 250;
/// Seconds in which it comes in and goes
const IN: f32 = 0.22;
const OUT: f32 = 0.10;

/// Points that a decoder is given for a print: what it needs in memory grows with them.
const ROOM: [u32; 2] = [640 * 480, 1024 * 576];
/// Bytes read for one place at most. A file without an index would else be read from its beginning.
const BYTES: u32 = 4 << 20;
/// Packets until a picture has to come, and until it is not a black one
const FEW: usize = 12;
const MANY: usize = 60;
/// Tries until the decoder is free, 200 ms apart
const TRIES: u8 = 25;

/// The picture, 5-6-5
#[derive(Debug, PartialEq)]
pub struct Print {
    pub w: u16,
    pub h: u16,
    points: Vec<u16>,
    /// How much is to be seen on it: 0 it has one colour
    worth: u32,
}
/// What the job works on for the page
type Answer = Arc<Try<Option<Option<Print>>>>;

/// Reads only so many bytes.
struct Thrifty {
    src: Box<dyn Source>,
    left: Arc<AtomicU32>,
}
impl Source for Thrifty {
    fn len(&self) -> u64 {
        self.src.len()
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let left = self.left.load(Relaxed).checked_sub(buf.len() as u32).ok_or(Error::Stopped)?;
        self.left.store(left, Relaxed);
        self.src.read_at(at, buf)
    }
}
struct Open {
    // Use the same reader as playback. Specialising it for Thrifty links a second copy of every film format.
    film: Film<Box<dyn Source>>,
    left: Arc<AtomicU32>,
    /// How the pictures of two eyes lie in one, and all that `above` wants to know of a shape
    screen: Screen,
    pair: Pair,
    /// Place in `Info::tracks`
    pictures: usize,
    /// Places to try, the first one last; the last whole picture that was gone to
    places: Vec<i64>,
    key: Option<i64>,
    /// Packets since that place, and what is in the hand
    sent: usize,
    data: Vec<u8>,
}
struct Camera {
    path: String,
    new: bool,
    place: Option<Place>,
    tries: u8,
    lens: Option<Box<dyn Lens>>,
    open: Option<Open>,
    best: Option<Print>,
    answer: Answer,
}
impl Job for Camera {
    fn step(&mut self, b: &Bench) -> Go {
        if b.hurry {
            return Go::Over;
        }
        let Some(card) = b.reading() else { return Go::Wait(BUSY) };
        if self.lens.is_none() {
            self.lens = b.lens();
            if self.lens.is_none() {
                self.tries += 1;
                return if self.tries < TRIES { Go::Wait(200) } else { self.done() };
            }
        }
        match self.go(card) {
            Ok(true) => Go::On,
            // what has been found until then is better than nothing
            _ => self.done(),
        }
    }
}
impl Camera {
    fn job(path: &str, place: Option<Place>, new: bool) -> (Work, Answer) {
        let (path, answer) = (path.into(), Answer::default());
        let camera = Camera { path, new, place, tries: 0, lens: None, open: None, best: None, answer: answer.clone() };
        (Work::new(camera), answer)
    }
    fn done(&mut self) -> Go {
        // the decoder may be wanted at once
        (self.open, self.lens) = (None, None);
        if let Some(mut a) = self.answer.get() {
            *a = Some(self.best.take());
            return Go::Over;
        }
        Go::Wait(1)
    }
    /// One step: the file is opened, or gone to a place, or a packet is decoded. False when there is nothing more to do
    fn go(&mut self, card: &dyn Files) -> Res<bool> {
        let Some(lens) = &mut self.lens else { return Ok(false) };
        let Some(o) = &mut self.open else {
            self.open = Some(open(card, &self.path, self.new, self.place, &mut **lens)?);
            return Ok(true);
        };
        let Some(&to) = o.places.last() else { return Ok(false) };
        if o.sent == 0 {
            o.left.store(BYTES, Relaxed);
            let key = o.film.seek(to);
            // where everything leads to the same place the last one goes on from there
            if key.is_err() || o.key == key.ok() && o.places.len() > 1 {
                // the same picture again, or the file is torn off before it
                o.places.pop();
                return Ok(!o.places.is_empty());
            }
            lens.flush();
            o.key = key.ok();
        }
        let Ok(Some(packet)) = o.film.packet(&mut o.data) else {
            (o.sent, _) = (0, o.places.pop());
            return Ok(!o.places.is_empty());
        };
        o.sent += 1;
        // a broken one is lost, not the film
        _ = lens.send(&o.data);
        let mut shot = lens.next().unwrap_or(None);
        if packet.track != o.pictures {
            // for the other eye: only what follows is made out of it
            return Ok(true);
        }
        let mut ended = false;
        if shot.is_none() && (o.sent == 1 || o.sent >= FEW) {
            // it waits for others: nothing else comes, so it lets go of what it has
            _ = lens.send(&[]);
            ended = true;
            shot = lens.next().unwrap_or(None);
            if shot.is_none() {
                lens.flush();
                if o.sent == 1 {
                    // the first one alone was not enough. It is part of what follows
                    _ = lens.send(&o.data);
                    return Ok(true);
                }
            }
        }
        let more = match shot {
            Some(s) => {
                let print = develop(&**lens, s, &o.screen, o.pair)?;
                if self.best.as_ref().is_none_or(|b| b.worth < print.worth) {
                    self.best = Some(print);
                }
                let good = self.best.as_ref().is_some_and(|b| b.worth >= WORTH);
                if good {
                    return Ok(false);
                }
                // black: further on, or, where every place is the beginning, picture after picture
                let more = o.places.len() == 1 && o.sent < MANY;
                if more && ended {
                    lens.flush();
                    _ = lens.send(&o.data);
                }
                more
            }
            None => o.sent < FEW,
        };
        if !more {
            (o.sent, _) = (0, o.places.pop());
        }
        Ok(!o.places.is_empty())
    }
}
fn open(card: &dyn Files, path: &str, new: bool, place: Option<Place>, lens: &mut dyn Lens) -> Res<Open> {
    let left = Arc::new(AtomicU32::new(BYTES));
    let src: Box<dyn Source> = Box::new(Thrifty { src: card.open(path)?, left: left.clone() });
    let mut film = Film::open(src, files::name(path))?;
    if !film.info().video().is_some_and(ft_video::Video::software) {
        return Err(Error::Unsupported("video"));
    }
    let limit: Limit = film.info().plan(new, false);
    if limit.half {
        film.halve();
    }
    let info = film.info();
    let (pictures, track) = info
        .tracks
        .iter()
        .enumerate()
        .find(|(_, t)| matches!(t.kind, Kind::Picture(_)))
        .ok_or(Error::Unsupported("video"))?;
    if info.width as u32 * info.height as u32 > ROOM[new as usize] || info.width > 1024 || info.height > 576 {
        return Err(Error::TooBig);
    }
    let (kind, w, h) = info.code(track);
    lens.open(kind, w, h, &track.extra)?;
    let screen = Screen {
        size: (info.width, info.height),
        shape: (info.sar.0.max(1), info.sar.1.max(1)),
        other: info.other.map(|_| false),
        ..Screen::default()
    };
    let own = match info.stereo {
        _ if info.other.is_some() => Pair::Side,
        Stereo::Flat => Pair::None,
        Stereo::Side(false) => Pair::Side,
        Stereo::Side(true) => Pair::SideCrossed,
        Stereo::Stack(false) => Pair::Stack,
        Stereo::Stack(true) => Pair::StackCrossed,
    };
    let pair = place.and_then(|p| PAIRS.get((p.deep as usize).checked_sub(1)?).copied()).unwrap_or(own);
    // films begin with black and names
    let long = info.duration.max(0);
    let mut places: Vec<i64> = [0, long / 100 * 45, long / 4, long / 10].into();
    if let Some(p) = place.filter(Place::begun) {
        places.push(p.at as i64 * 1_000_000);
    }
    let other = info.other.filter(|_| !info.video().is_some_and(ft_video::Video::alone));
    film.want(1 << pictures | other.map_or(0, |i| 1 << i));
    Ok(Open { film, left, screen, pair, pictures, places, key: None, sent: 0, data: Vec::new() })
}
/// With less than this it is a dark or a white screen.
const WORTH: u32 = 12;
/// Makes the picture small: every point is the mean of those that it stands for.
fn develop(lens: &dyn Lens, shot: Shot, screen: &Screen, pair: Pair) -> Res<Print> {
    let screen = Screen { size: (shot.w, shot.h), ..screen.clone() };
    let (eye, point) = above::eye(&screen, pair, false);
    let wide = eye.w * point;
    if eye.w < 2.0 || eye.h < 2.0 || wide < 1.0 {
        return Err(Error::Bad("size"));
    }
    let k = (MOST.0 / wide).min(MOST.1 / eye.h);
    let side = |n: f32, most: f32| (libm::roundf(n * k).clamp(8.0, most)) as usize;
    let (w, h) = (side(wide, MOST.0), side(eye.h, MOST.1));
    let mut points = Vec::new();
    points.try_reserve_exact(w * h).map_err(|_| Error::NoMemory)?;
    let (x0, y0) = (eye.x as usize, eye.y as usize);
    let cut = |i: usize, n: usize, all: f32| i * all as usize / n;
    // three sums and how many, for each column
    let mut sums = [[0u32; 4]; MOST.0 as usize];
    let mut light = [0u32; 256];
    for y in 0..h {
        sums[..w].fill([0; 4]);
        let from = y0 + cut(y, h, eye.h);
        let to = (y0 + cut(y + 1, h, eye.h)).max(from + 1);
        // every second row is enough for the large ones
        for row in (from..to).step_by(((to - from) / 4).max(1)) {
            let rows = [lens.row(0, row), lens.row(1, row / 2), lens.row(2, row / 2)];
            for (x, s) in sums[..w].iter_mut().enumerate() {
                let a = x0 + cut(x, w, eye.w);
                let b = (x0 + cut(x + 1, w, eye.w)).max(a + 1);
                let part = |r: &[u8], a: usize, b: usize| -> u32 {
                    r.get(a..b.min(r.len())).map_or(0, |r| r.iter().map(|&v| v as u32).sum())
                };
                s[0] += part(rows[0], a, b);
                s[3] += (b - a) as u32;
                let half = (a / 2, (a / 2 + 1).max(b / 2));
                let n = (half.1 - half.0) as u32;
                // as many as there are of the light, so that one number divides all
                s[1] += part(rows[1], half.0, half.1) * (b - a) as u32 / n;
                s[2] += part(rows[2], half.0, half.1) * (b - a) as u32 / n;
            }
        }
        for s in &sums[..w] {
            let [l, u, v] = [s[0], s[1], s[2]].map(|n| ((n + s[3] / 2) / s[3]).min(255) as i32);
            light[l as usize] += 1;
            points.push(colour(l, u - 128, v - 128, shot.full, shot.bt709));
        }
    }
    let all = (w * h) as u32;
    let mean = light.iter().enumerate().map(|(i, n)| i as u32 * n).sum::<u32>() / all;
    let worth = light.iter().enumerate().map(|(i, n)| (i as u32).abs_diff(mean) * n).sum::<u32>() / all;
    Ok(Print { w: w as u16, h: h as u16, points, worth })
}
/// The same colours as the chip that shows the film makes
fn colour(l: i32, u: i32, v: i32, full: bool, hd: bool) -> u16 {
    // in 1/256
    let (up, l) = if full { (256, l) } else { (298, l - 16) };
    let k = match (hd, full) {
        (false, false) => [409, 100, 208, 516],
        (false, true) => [359, 88, 183, 454],
        (true, false) => [459, 55, 136, 541],
        (true, true) => [403, 48, 120, 475],
    };
    let c = |n: i32| ((up * l + n + 128) >> 8).clamp(0, 255) as u16;
    let (r, g, b) = (c(k[0] * v), c(-k[1] * u - k[2] * v), c(k[3] * u));
    (r >> 3) << 11 | (g >> 2) << 5 | b >> 3
}

pub fn still(path: &str, new: bool) -> (Work, impl Fn() -> Option<super::Still>) {
    let (work, answer) = Camera::job(path, None, new);
    (work, move || answer.get()?.take()?.map(|p| (p.w, p.h, p.points)))
}

/// Whose print, and from where: after an evening with the film it is another one.
type Of = (u32, u16);
#[derive(Default)]
pub struct Prints {
    /// `None`: there is none to be had.
    kept: Vec<(Of, Option<Print>)>,
    asks: Option<(Of, Watch, Answer)>,
    /// The one that is wanted, and milliseconds since then
    wants: Option<(Of, u32)>,
    /// The one in the texture, its size, and how far it is there
    lies: Option<(Of, (f32, f32))>,
    here: f32,
    up: Vec<Upload>,
    made: bool,
}
impl Prints {
    /// `film`: the tape that lies there alone, with a picture to be had. True while something moves
    pub fn step(&mut self, film: Option<Tape>, dt: u32, new: bool, out: &mut Vec<Intent>) -> bool {
        let of = film.as_ref().map(|f| (f.mark, f.place.filter(Place::begun).map_or(0, |p| p.at)));
        match (&mut self.wants, of) {
            (Some(w), Some(of)) if w.0 == of => w.1 = w.1.saturating_add(dt),
            (w, of) => *w = of.map(|of| (of, 0)),
        }
        if let Some((of, answer)) = self.asks.as_ref().and_then(|(of, w, a)| {
            let mut slot = a.get()?;
            let picture = slot.take().or_else(|| w.is_over().then_some(None))?;
            Some((*of, picture))
        }) {
            self.asks = None;
            if self.kept.len() >= KEPT {
                _ = self.kept.remove(0);
            }
            self.kept.push((of, answer));
        }
        if self.asks.as_ref().is_some_and(|a| Some(a.0) != of) {
            self.stop();
        }
        let seconds = dt as f32 / 1000.0;
        if self.lies.is_some_and(|l| Some(l.0) != of) {
            // the hand takes it away with the tape
            let moves = kit::toward(&mut self.here, 0.0, seconds, OUT);
            if !moves || self.here <= 0.0 {
                (self.lies, self.here) = (None, 0.0);
            }
            return true;
        }
        let (Some(of), Some(film)) = (of, film) else { return false };
        if self.lies.is_some() {
            return kit::toward(&mut self.here, 1.0, seconds, IN);
        }
        match self.kept.iter().position(|k| k.0 == of) {
            Some(i) => {
                // the one that was looked at last goes last
                let k = self.kept.remove(i);
                let size = k.1.as_ref().map(|p| (p.w as f32, p.h as f32));
                if let Some(p) = &k.1 {
                    self.lay(p);
                }
                self.kept.push(k);
                self.lies = size.map(|s| (of, s));
                size.is_some()
            }
            None => {
                if self.asks.is_none() && self.wants.is_some_and(|w| w.1 >= CALM) {
                    let (work, answer) = Camera::job(film.path, film.place, new);
                    let watch = work.send(out);
                    self.asks = Some((of, watch, answer));
                }
                false
            }
        }
    }
    fn lay(&mut self, p: &Print) {
        self.up.clear();
        if !core::mem::replace(&mut self.made, true) {
            self.up.push(Upload { tex: TEX, what: Fill::Make { w: SIDE, h: SIDE, clear: false, smooth: true } });
        }
        // the last row and column once more: it is drawn askew
        let side = |n: u16| (n + 8) & !7;
        let (w, h) = (side(p.w), side(p.h));
        let point = |x: usize, y: usize| p.points[y.min(p.h as usize - 1) * p.w as usize + x.min(p.w as usize - 1)];
        let tiles = tiled(w as usize, h as usize, point);
        self.up.push(Upload { tex: TEX, what: Fill::Part { x: 0, y: 0, w, h, tiles } });
    }
    /// A film wants the decoder.
    pub fn stop(&mut self) {
        if let Some((_, work, _)) = self.asks.take() {
            work.stop();
        }
    }
    /// The picture is given back with the next `uploads`.
    pub fn leave(&mut self) {
        self.stop();
        self.up.clear();
        self.lies = None;
        if core::mem::take(&mut self.made) {
            self.up.push(Upload { tex: TEX, what: Fill::Drop });
        }
    }
    /// Whose print lies there, its size, and how much is to be seen on it
    #[cfg(test)]
    pub fn seen(&self) -> Option<(Of, (f32, f32), u32)> {
        let (of, size) = self.lies?;
        Some((of, size, self.kept.iter().find(|k| k.0 == of)?.1.as_ref()?.worth))
    }
    pub fn uploads(&mut self, out: &mut Vec<Upload>) {
        out.append(&mut self.up);
    }
    pub fn draw(&self, p: &mut Pen) {
        let Some((_, (w, h))) = self.lies.filter(|_| self.here > 0.0) else { return };
        let away = 1.0 - kit::ease(self.here);
        let (wide, high) = (w + 2.0 * RIM, h + 2.0 * RIM);
        let middle = (CORNER.0 - wide / 2.0 + away * (wide + 20.0), CORNER.1 - high / 2.0 + away * 14.0);
        let on = kit::askew(p, middle, (wide, high), ANGLE + away * 0.12, kit::Stock::White, kit::Ruling::Plain, 0.0);
        picture(p, &on, (w, h));
    }
}
fn picture(p: &mut Pen, on: &Askew, (w, h): (f32, f32)) {
    let at = Rect::new(-w / 2.0, -h / 2.0, w, h);
    let from = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
    p.l.card(TEX, on.corners(at), from, Rgba::WHITE, [0.0; 4]);
    // glossy paper: the light of the lamp runs over it
    let shine = [(-w / 2.0, -h / 2.0), (w * 0.12, -h / 2.0), (-w / 2.0, h / 2.0), (-w * 0.30, h / 2.0)];
    let c = |a| Rgba([255, 255, 255, a]);
    let corners = shine.map(|(x, y)| on.at(x, y));
    p.l.quad(Tex::NONE, Blend::Alpha, corners, [(0.0, 0.0); 4], [c(34), c(10), c(20), c(0)], [0.0; 4]);
}
/// A tape as the print has to know it
pub struct Tape<'a> {
    pub path: &'a str,
    pub mark: u32,
    pub place: Option<Place>,
}

#[test]
fn a_print_still_has_a_read_limit_through_the_shared_reader() {
    let left = Arc::new(AtomicU32::new(4));
    let mut src: Box<dyn Source> = Box::new(Thrifty { src: Box::new(&b"12345"[..]), left: left.clone() });
    let mut buf = [0; 4];
    assert_eq!(src.read_at(0, &mut buf), Ok(4));
    assert_eq!(src.read_at(4, &mut buf[..1]), Err(Error::Stopped));
    left.store(1, Relaxed);
    assert_eq!(src.read_at(4, &mut buf[..1]), Ok(1));
    assert_eq!(&buf, b"5234");
}
