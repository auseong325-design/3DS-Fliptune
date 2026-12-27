// SPDX-License-Identifier: GPL-3.0-only
//! Small prints, 31 of them on one texture: each with its white rim, the way up it was taken. The page lays a list on the counter
//! of the worker in every frame that asks for others, the most urgent first. Pictures that carry a small one in their head come at
//! once; whoever has to be decoded whole for it waits until the large picture above has been read. What was not seen for longest
//! makes room.
use super::lay::{colour, without_bars};
use alloc::{string::String, sync::Arc, vec::Vec};
use ft_base::{sync::Try, Error, Files, Res};
use ft_draw::{tiled, Fill, Sprite, Tex, Upload};
use ft_image::{Fit, Picture};
use ft_photo::{Info, Job as Decode, Layer};
use ft_view::{
    work::{Bench, Go, Job, Work},
    Intent,
};

const CELL: u16 = 64;
const SIDES: (u16, u16) = (512, 256);
const PLACES: usize = 31;
/// The rim of a print, and the most that is left for the picture
const RIM: u16 = 3;
pub const MOST: u16 = CELL - 2 * RIM;
/// Memory for decoding one
const ROOM: usize = 1200 << 10;
/// Frames until the card is asked again
const RETRY: u32 = 120;
/// Points that are decoded whole without anybody noticing: a picture of the screen
const FEW: u32 = 400 * 240 + 1;
pub use ft_photo::PAPER;
/// Photo paper on which nothing is to be seen yet
const EMPTY: [u8; 3] = [222, 220, 212];

#[derive(Clone, Copy, PartialEq)]
enum State {
    Free,
    Waiting,
    Here(u16, u16),
    Not,
}
struct Place {
    path: String,
    key: u32,
    seen: u32,
    state: State,
}
/// A print, ready for the texture, with its rim
pub struct Small {
    w: u16,
    h: u16,
    tiles: Vec<u8>,
}
/// What lies between the page and the worker
#[derive(Default)]
struct Counter {
    /// The ones that are needed and not here, the most urgent first
    wanted: Vec<(u32, String)>,
    made: Vec<Made>,
    /// The large picture is there: now those may come that take long.
    calm: bool,
    /// Those that are left all take long.
    slow: bool,
    /// The worker has nothing more to do and has gone.
    over: bool,
}
struct Made {
    key: u32,
    print: Res<(Info, Small)>,
}
pub struct Prints {
    tex: Tex,
    places: Vec<Place>,
    counter: Arc<Try<Counter>>,
    work: Option<Work>,
    /// What was asked for last
    list: Vec<u32>,
    calm: bool,
    /// Something that can come at once is on its way.
    hurry: bool,
    fresh: Vec<(usize, Small)>,
    /// What was read in the heads of the files
    pub told: Vec<(String, Info)>,
    frame: u32,
    rest: u32,
    made: bool,
    gone: bool,
}
impl Prints {
    pub fn on(tex: Tex) -> Prints {
        let free = || Place { path: String::new(), key: 0, seen: 0, state: State::Free };
        Prints {
            tex,
            places: (0..PLACES).map(|_| free()).collect(),
            counter: Arc::default(),
            work: None,
            list: Vec::new(),
            calm: true,
            hurry: false,
            fresh: Vec::new(),
            told: Vec::new(),
            frame: 0,
            rest: 0,
            made: false,
            gone: false,
        }
    }
    /// Once in every frame: `seen`, the most urgent first. `calm`: nothing else is read at the moment.
    pub fn show<'a>(&mut self, seen: impl Iterator<Item = &'a str>, calm: bool, out: &mut Vec<Intent>) {
        self.frame += 1;
        self.rest = self.rest.saturating_sub(1);
        let (mut list, mut n) = ([0; PLACES], 0);
        for path in seen {
            let i = match self.find(path) {
                Some(i) => i,
                None => {
                    let age = |&i: &usize| if self.places[i].state == State::Free { 0 } else { self.places[i].seen };
                    let oldest = (0..PLACES).min_by_key(age).filter(|&i| self.places[i].seen != self.frame);
                    let Some(i) = oldest else { continue };
                    self.places[i] = Place { path: path.into(), key: key(path), seen: 0, state: State::Waiting };
                    i
                }
            };
            let first = self.places[i].seen != self.frame;
            self.places[i].seen = self.frame;
            if first && self.places[i].state == State::Waiting {
                (list[n], n) = (i, n + 1);
            }
        }
        self.ask(&list[..n], calm, out);
    }
    fn ask(&mut self, list: &[usize], calm: bool, out: &mut Vec<Intent>) {
        let gone = self.work.as_ref().is_none_or(|w| w.is_over());
        let same = self.list.iter().copied().eq(list.iter().map(|&i| self.places[i].key));
        if self.rest > 0 || same && self.calm == calm && (!gone || list.is_empty()) {
            return;
        }
        // the worker looks at it at this very moment: in the next frame then
        let Some(mut c) = self.counter.get() else { return };
        c.wanted.clear();
        c.wanted.extend(list.iter().map(|&i| (self.places[i].key, self.places[i].path.clone())));
        (c.calm, c.slow) = (calm, false);
        let begins = !list.is_empty() && (gone || c.over);
        c.over &= !begins;
        drop(c);
        (self.calm, self.hurry) = (calm, !list.is_empty());
        self.list.clear();
        self.list.extend(list.iter().map(|&i| self.places[i].key));
        if begins {
            // also after the console was closed
            let work = Work::new(Darkroom {
                counter: self.counter.clone(),
                quick: None,
                slow: None,
                late: Vec::new(),
                made: None,
            });
            out.push(Intent::Work(work.clone()));
            self.work = Some(work);
        }
    }
    /// Prints that come at once are on their way.
    pub fn hurries(&self) -> bool {
        self.hurry
    }
    /// Some of those that are seen are not here.
    pub fn lacks(&self) -> bool {
        !self.list.is_empty()
    }
    /// True when one has come.
    pub fn step(&mut self) -> bool {
        let Some(mut c) = self.counter.get() else { return false };
        let made = core::mem::take(&mut c.made);
        self.hurry &= !c.slow && !c.over;
        drop(c);
        let news = !made.is_empty();
        for m in made {
            self.list.retain(|&k| k != m.key);
            let Some(i) = self.places.iter().position(|p| p.key == m.key && p.state == State::Waiting) else {
                continue;
            };
            self.places[i].state = match m.print {
                Ok((info, s)) => {
                    let state = State::Here(s.w, s.h);
                    self.fresh.push((i, s));
                    // nobody asks for them while the envelopes lie there
                    if self.told.len() > 2 * PLACES {
                        self.told.remove(0);
                    }
                    self.told.push((self.places[i].path.clone(), info));
                    state
                }
                Err(Error::Io(_) | Error::NoMemory) => {
                    (self.rest, self.hurry) = (RETRY, false);
                    self.list.clear();
                    State::Waiting
                }
                Err(_) => State::Not,
            };
        }
        news
    }
    /// One that was made of the large picture
    pub fn put(&mut self, path: &str, s: Small) {
        let Some(i) = self.find(path).filter(|&i| self.places[i].state == State::Waiting) else { return };
        self.places[i].state = State::Here(s.w, s.h);
        self.fresh.push((i, s));
    }
    fn find(&self, path: &str) -> Option<usize> {
        let key = key(path);
        self.places.iter().position(|p| p.key == key && p.state != State::Free && p.path == path)
    }
    /// The small print is drawn below even on the frame that uploads it.
    pub fn ready(&self, path: &str) -> bool {
        self.find(path).is_some_and(|i| matches!(self.places[i].state, State::Here(..)))
    }
    /// Its picture without the rim, when it is in the texture
    pub fn picture(&self, path: &str) -> Option<Sprite> {
        let i = self.find(path).filter(|&i| !self.fresh.iter().any(|f| f.0 == i))?;
        let State::Here(w, h) = self.places[i].state else { return None };
        let (x, y) = place(i);
        Some(Sprite { tex: self.tex, x: x + RIM, y: y + RIM, w: w - 2 * RIM, h: h - 2 * RIM, scale: 1 })
    }
    /// The print, or an empty one as long as it is not here
    pub fn get(&self, path: &str) -> Sprite {
        let here = self.find(path).and_then(|i| match self.places[i].state {
            State::Here(w, h) => Some((i, w, h)),
            _ => None,
        });
        let (i, w, h) = here.unwrap_or((PLACES, CELL, 50));
        let (x, y) = place(i);
        Sprite { tex: self.tex, x, y, w, h, scale: 1 }
    }
    pub fn uploads(&mut self, out: &mut Vec<Upload>) {
        if core::mem::take(&mut self.gone) {
            out.push(Upload { tex: self.tex, what: Fill::Drop });
            return;
        }
        if !core::mem::replace(&mut self.made, true) {
            out.push(Upload { tex: self.tex, what: Fill::Make { w: SIDES.0, h: SIDES.1, clear: false, smooth: true } });
            let point = |x: usize, y: usize| {
                let inside = (3..61).contains(&x) && (3..47).contains(&y);
                colour(if inside { EMPTY } else { PAPER })
            };
            let (x, y) = place(PLACES);
            let tiles = tiled(CELL as usize, CELL as usize, point);
            out.push(Upload { tex: self.tex, what: Fill::Part { x, y, w: CELL, h: CELL, tiles } });
        }
        for (i, s) in self.fresh.drain(..) {
            let (x, y) = place(i);
            out.push(Upload { tex: self.tex, what: Fill::Part { x, y, w: CELL, h: CELL, tiles: s.tiles } });
        }
    }
    /// Gives the texture back with the next `uploads`.
    pub fn leave(&mut self) {
        if let Some(w) = self.work.take() {
            w.stop();
        }
        self.counter = Arc::default();
        self.list.clear();
        self.told.clear();
        self.fresh.clear();
        self.hurry = false;
        self.places.iter_mut().for_each(|p| p.state = State::Free);
        self.gone = core::mem::take(&mut self.made);
    }
}
fn key(path: &str) -> u32 {
    path.bytes().fold(0x811C_9DC5, |k, b| (k ^ b as u32).wrapping_mul(0x0100_0193))
}
fn place(i: usize) -> (u16, u16) {
    let row = (SIDES.0 / CELL) as usize;
    ((i % row) as u16 * CELL, (i / row) as u16 * CELL)
}

/// One that is being made
struct Make {
    key: u32,
    info: Info,
    layer: Layer,
    job: Decode,
}
impl Make {
    fn new(key: u32, path: &str, card: &dyn Files) -> Res<Make> {
        let fit = Fit { w: MOST, h: MOST, fill: false };
        let (info, layer, job) = super::small_file(card, path, true, fit, ROOM)?;
        Ok(Make { key, info, layer, job })
    }
    /// It is here in a moment.
    fn is_quick(&self) -> bool {
        self.layer == Layer::Thumbnail || (self.info.w as u32 * self.info.h as u32) < FEW
    }
    fn finish(self) -> Res<(Info, Small)> {
        let ft_photo::Answer::Pixels(p) = self.job.finish()? else { return Err(Error::Short) };
        let p = if self.layer == Layer::Thumbnail { without_bars(p, &self.info)? } else { p };
        // most are small enough by now; the others were decoded whole
        let most = MOST as usize;
        let by = (p.w as usize).div_ceil(most).max((p.h as usize).div_ceil(most)).max(1);
        Ok((self.info, rimmed(smaller(p, by)?.turned(self.info.orientation)?)))
    }
}
/// The worker's side
struct Darkroom {
    counter: Arc<Try<Counter>>,
    quick: Option<Make>,
    /// One that takes long, and those whose heads said that they will
    slow: Option<Make>,
    late: Vec<u32>,
    /// One that is finished and does not lie on the counter yet
    made: Option<Made>,
}
impl Job for Darkroom {
    fn step(&mut self, b: &Bench) -> Go {
        if b.hurry {
            return Go::Over;
        }
        let Some(card) = b.reading() else { return Go::Wait(50) };
        let (next, calm) = {
            // the page looks at it at this very moment
            let Some(mut c) = self.counter.get() else { return Go::Wait(1) };
            if let Some(m) = self.made.take() {
                c.wanted.retain(|w| w.0 != m.key);
                c.made.push(m);
            }
            // nobody looks at these any more
            let wanted = |k: u32| c.wanted.iter().any(|w| w.0 == k);
            self.quick = self.quick.take().filter(|m| wanted(m.key));
            self.slow = self.slow.take().filter(|m| wanted(m.key));
            if c.wanted.is_empty() {
                c.over = true;
                return Go::Over;
            }
            let late = &self.late;
            let first = |c: &Counter, slow| c.wanted.iter().find(|w| late.contains(&w.0) == slow).cloned();
            let mut next = if self.quick.is_some() { None } else { first(&c, false) };
            c.slow = self.quick.is_none() && next.is_none();
            if c.slow && c.calm && self.slow.is_none() {
                next = first(&c, true);
            }
            (next, c.calm)
        };
        if let Some((key, path)) = next {
            match Make::new(key, &path, card) {
                Ok(m) if m.is_quick() => self.quick = Some(m),
                Ok(m) if self.late.contains(&key) => self.slow = Some(m),
                // its time comes when all the others are here
                Ok(_) => self.late.push(key),
                Err(e) => self.made = Some(Made { key, print: Err(e) }),
            }
            return Go::On;
        }
        let one = if self.quick.is_some() { &mut self.quick } else { &mut self.slow };
        let Some(m) = one.as_mut().filter(|m| calm || m.is_quick()) else { return Go::Wait(30) };
        let key = m.key;
        let print = match super::some_steps(&mut m.job) {
            Ok(false) => return Go::On,
            Ok(true) => one.take().map_or(Err(Error::Stopped), Make::finish),
            Err(e) => {
                *one = None;
                Err(e)
            }
        };
        self.made = Some(Made { key, print });
        Go::On
    }
}
/// A picture of at most `MOST` points each way with the white rim round it
pub fn rimmed(p: Picture) -> Small {
    let (w, h) = (p.w as usize, p.h as usize);
    let rim = RIM as usize;
    let point = |x: usize, y: usize| {
        let (x, y) = (x.wrapping_sub(rim), y.wrapping_sub(rim));
        if x < w && y < h {
            let at = (y * w + x) * 3;
            colour([p.rgb[at], p.rgb[at + 1], p.rgb[at + 2]])
        } else {
            colour(PAPER)
        }
    };
    let tiles = tiled(CELL as usize, CELL as usize, point);
    Small { w: p.w + 2 * RIM, h: p.h + 2 * RIM, tiles }
}
/// The mean of `by` times `by` points for each one
fn smaller(p: Picture, by: usize) -> Res<Picture> {
    if by == 1 {
        return Ok(p);
    }
    let wide = p.w as usize;
    let (w, h) = ((wide / by).max(1), (p.h as usize / by).max(1));
    let mut rgb = ft_base::room::zeros(w * h * 3)?;
    for (i, to) in rgb.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let (x, y) = (i % w * by, i / w * by);
        let (mut sum, mut n) = ([0u32; 3], 0);
        for v in y..(y + by).min(p.h as usize) {
            for u in x..(x + by).min(wide) {
                (0..3).for_each(|k| sum[k] += p.rgb[(v * wide + u) * 3 + k] as u32);
                n += 1;
            }
        }
        *to = sum.map(|s| (s / n.max(1)) as u8);
    }
    Ok(Picture { w: w as u16, h: h as u16, rgb })
}
