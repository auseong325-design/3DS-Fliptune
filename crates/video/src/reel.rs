// SPDX-License-Identifier: MIT
//! The pictures of a film: from the file through the decoder into the memory of the picture chip, a few of them ahead of time.
//! `Reel` runs in a thread of its own, `Link` is what it shares with the main thread. That one says where the sound is and
//! takes the picture whose time has come; it never waits, and neither does the sound: what comes too late is left out.
use super::*;
use alloc::{boxed::Box, collections::VecDeque, sync::Arc};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use ft_base::{sync::Try, Step};

/// Pictures in memory: the one that is seen, the one that takes its place, and two ahead.
pub const SLOTS: usize = 4;
/// Milliseconds: a picture is shown at least this often, however late it is.
const AT_LEAST: u32 = 250;
/// Lost so much behind the sound: only whole pictures until it is made up for.
const FAR: i64 = 1_500_000;
/// A clock reset must not fill all the slots with pictures due hours from now.
const GAP: i64 = 8_000_000;

/// Near enough for somebody who looks for a place. A file without an index begins to be read at its beginning.
const NEAR: i64 = 15_000_000;

/// Decoder and screen of a console.
pub trait Lamp: Send {
    /// `plan`: what `Info::plan` said. An error for `Plan::Mvd` means: ask again without it. It may be opened a second time,
    /// when the video chip has failed.
    fn open(&mut self, info: &Info, plan: Plan) -> Res<()>;
    /// A packet; an empty one at the end of the film. False: take the finished pictures first.
    fn send(&mut self, data: &[u8], pts: i64) -> Res<bool>;
    /// The time of the next finished picture. It stays the present one until the next call.
    fn next(&mut self) -> Res<Option<i64>>;
    /// Begins to put the present picture into this place. False: not possible at the moment.
    /// `below`: under the other one, which is that of the left eye.
    fn paint(&mut self, slot: usize, below: bool) -> Res<bool>;
    /// Is that done?
    fn painted(&mut self) -> Res<bool>;
    /// 0 all pictures, 1 leaves out what no other picture needs, 2 only whole ones
    fn skip(&mut self, how: u8);
    fn flush(&mut self);
    /// After an error: the video chip has failed and nobody shall ask it again; what happened, for the trouble log. It is told once.
    fn gone(&mut self) -> Option<String> {
        None
    }
}
use can::{Limit, Plan};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Opening,
    /// `Link::about` tells what it is.
    Runs,
    /// Every picture has been handed out.
    Over,
    /// Larger or heavier than this console can show; `about` tells
    Heavy,
    Failed(Error),
}
/// What the page shows of a film
#[derive(Debug)]
pub struct About {
    pub width: u16,
    pub height: u16,
    /// Shape of a point
    pub sar: (u32, u32),
    pub fps: (u32, u32),
    pub ms: u32,
    pub stereo: Stereo,
    /// The film has a second row of pictures for the right eye.
    pub other: bool,
    pub video: Option<Video>,
    pub limit: Limit,
    /// Languages of the sound tracks that can be played, and of the words inside
    pub sounds: Vec<String>,
    pub words: Vec<String>,
    /// There is a sound track, but nothing here can play it.
    pub mute: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Wish {
    no: u32,
    to: i64,
    /// Any picture near that place will do, but soon.
    near: bool,
    /// Which words of those inside; 0 none
    words: usize,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Slot {
    #[default]
    Free,
    Wet,
    /// Belongs to the wish with this number, and its time
    Ready(u32, i64),
    Front,
}
#[derive(Default)]
struct Told {
    state: State,
    about: Option<Arc<About>>,
}
/// Between the two threads
#[derive(Default)]
pub struct Link {
    wish: Try<Wish>,
    /// Number of the newest wish; the thread looks at the wish only when it has changed.
    no: AtomicU32,
    /// Number of the wish that the thread is at
    turned: AtomicU32,
    told: Try<Told>,
    slots: Try<[Slot; SLOTS]>,
    words: Try<Words>,
    /// The film is seen with depth: the pictures of the right eye are wanted, too.
    pub deep: AtomicBool,
    /// Which slots have both, and whether the one that is seen now has
    two: [AtomicBool; SLOTS],
    pub both: AtomicBool,
    /// Milliseconds: where the film is
    now: AtomicU32,
    pub shut: AtomicBool,
    /// The next picture is shown at once, whatever its time: the first one at a new place.
    pub still: AtomicBool,
    /// Pictures that were shown, and left out
    pub shown: AtomicU32,
    pub lost: AtomicU32,
    /// Something for the trouble log
    pub trouble: Try<Option<String>>,
}
impl Link {
    /// Main thread. False: the other one is at it, ask again with the next picture.
    pub fn go(&self, to_ms: u32, near: bool, words: usize) -> bool {
        let Some(mut w) = self.wish.get() else { return false };
        *w = Wish { no: w.no.wrapping_add(1).max(1), to: to_ms as i64 * 1000, near, words };
        self.now.store(to_ms, Relaxed);
        self.still.store(true, Relaxed);
        self.no.store(w.no, Release);
        true
    }
    /// The file could not even be opened.
    pub fn fail(&self, why: Error) {
        tell(self, State::Failed(why), None)
    }
    pub fn told(&self) -> Option<(State, Option<Arc<About>>)> {
        let t = self.told.get()?;
        // the end belongs to the place before
        let old = t.state == State::Over && self.turned.load(Acquire) != self.no.load(Relaxed);
        Some((if old { State::Runs } else { t.state }, t.about.clone()))
    }
    /// The film is at this place. Returns milliseconds until the next picture, 0 when its time has come.
    pub fn at(&self, ms: u32) -> Option<u32> {
        self.now.store(ms, Relaxed);
        let no = self.no.load(Acquire);
        // A busy queue is not an empty queue. At the end that difference decides whether the last picture is seen.
        let Some(slots) = self.slots.get() else { return Some(1) };
        let next = slots.iter().filter_map(|s| if let Slot::Ready(n, t) = *s { (n == no).then_some(t) } else { None });
        next.min().map(|t| (t.saturating_sub(ms as i64 * 1000) / 1000).clamp(0, 1000) as u32)
    }
    /// The first picture after `go` is there, or was taken already.
    pub fn ready(&self) -> bool {
        if !self.still.load(Relaxed) {
            return true;
        }
        let no = self.no.load(Acquire);
        self.slots.get().is_some_and(|s| s.iter().any(|s| matches!(s, Slot::Ready(n, _) if *n == no)))
    }
    /// Is there one to take?
    pub fn due(&self) -> bool {
        let left = self.at(self.now.load(Relaxed));
        left == Some(0) || left.is_some() && self.still.load(Relaxed)
    }
    /// Takes the picture whose time has come. The one before is free again: the picture chip must have finished with it.
    pub fn take(&self) -> Option<usize> {
        let any = self.still.load(Relaxed);
        let now = if any { i64::MAX } else { self.now.load(Relaxed) as i64 * 1000 + 2_000 };
        let no = self.no.load(Acquire);
        let mut slots = self.slots.get()?;
        let time = |s: &Slot| if let Slot::Ready(n, t) = *s { (n == no && t <= now).then_some(t) } else { None };
        let of = slots.iter().enumerate().filter_map(|(i, s)| Some((time(s)?, i)));
        // standing still it is the first one; going on it is the newest whose time has come
        let (time, i) = if any { of.min() } else { of.max() }?;
        for s in slots.iter_mut() {
            if *s == Slot::Front || matches!(*s, Slot::Ready(n, t) if n == no && t < time) {
                *s = Slot::Free;
            }
        }
        slots[i] = Slot::Front;
        self.both.store(self.two[i].load(Relaxed), Relaxed);
        self.still.store(false, Relaxed);
        self.shown.fetch_add(1, Relaxed);
        Some(i)
    }
    /// The words inside the film at this place
    pub fn line(&self, ms: u32, to: &mut String) -> Option<bool> {
        let words = self.words.get()?;
        let cue = words.at(ms)?;
        to.push_str(&cue.text);
        Some(cue.top)
    }
}

fn tell(link: &Link, state: State, about: Option<Arc<About>>) {
    // the main thread holds it for a moment only
    loop {
        if let Some(mut t) = link.told.get() {
            t.state = state;
            if about.is_some() {
                t.about = about;
            }
            return;
        }
        core::hint::spin_loop()
    }
}

/// What the lamp has to tell goes into the trouble log. True: the video chip is gone.
fn note(link: &Link, lamp: &mut impl Lamp) -> bool {
    let Some(why) = lamp.gone() else { return false };
    if let Some(mut t) = link.trouble.get() {
        *t = Some(why);
    }
    true
}
fn about(info: &Info, limit: Limit) -> Arc<About> {
    let tracks = || info.tracks.iter();
    Arc::new(About {
        width: info.width,
        height: info.height,
        sar: info.sar,
        fps: info.fps,
        ms: (info.duration / 1000).clamp(0, u32::MAX as i64) as u32,
        stereo: info.stereo,
        other: info.other.is_some(),
        video: info.video(),
        limit,
        sounds: info.sounds().map(|(i, _)| info.tracks[i].language.clone()).collect(),
        words: tracks().filter(|t| matches!(t.kind, Kind::Words(_))).map(|t| t.language.clone()).collect(),
        mute: info.sounds().next().is_none() && tracks().any(|t| matches!(t.kind, Kind::Sound(_) | Kind::Mute)),
    })
}
/// With the decoder that every console has. None: too heavy, and nobody wants to try it all the same.
fn plain(info: &Info, new: bool, force: bool) -> (Limit, Option<Plan>) {
    let limit = info.plan(new, false);
    let force = force && info.video().is_some_and(Video::software);
    let plan =
        if limit.plan == Plan::Refuse { (force && !limit.too_large).then_some(Plan::Skip) } else { Some(limit.plan) };
    (limit, plan)
}

pub struct Reel<S: Source, L: Lamp> {
    pub link: Arc<Link>,
    film: Film<S>,
    lamp: L,
    /// Place of the pictures in `Info::tracks`
    pictures: usize,
    /// Every one is whole: those that come too late need not even be decoded.
    alone: bool,
    span: i64,
    wish: Wish,
    ahead: VecDeque<(Packet, Vec<u8>)>,
    bytes: usize,
    most: usize,
    old: Vec<Vec<u8>>,
    /// The present picture of the lamp, not painted yet
    hand: Option<i64>,
    /// Being painted: its place, its time, whether it is one for the right eye
    wet: Option<(usize, i64, bool)>,
    /// Whether the newest picture is one for the right eye
    right: bool,
    /// One eye's picture is painted and waits for the other one: its place, its time, whether it is the right one
    half: Option<(usize, i64, bool)>,
    first: bool,
    /// A seek past the last picture may go back for it once.
    tail: bool,
    /// At least one picture came out of all this.
    some: bool,
    /// The film is read to its end; and the decoder has been told
    end: (bool, bool),
    skip: u8,
    light: u8,
    /// Last picture painted, or the latest discarded time during preroll.
    last: i64,
    /// Somebody wants to see it although it is too heavy.
    force: bool,
    /// The decoder has changed: it begins again at a whole picture before this place.
    again: Option<i64>,
    /// Nothing comes any more: too heavy for the decoder that is left.
    over: bool,
}
impl<S: Source, L: Lamp> Reel<S, L> {
    /// `most`: bytes of packets ahead. `force`: try it although it is too heavy.
    pub fn open(link: Arc<Link>, src: S, name: &str, mut lamp: L, new: bool, most: usize, force: bool) -> Option<Self> {
        let opened = Film::open(src, name).and_then(|mut film| {
            let info = film.info();
            // WMV3 needs its sequence header before the first packet. A missing
            // header is an unreadable film, not a failed decoder allocation.
            let first = info.tracks.iter().find(|t| matches!(t.kind, Kind::Picture(_)));
            if first.is_some_and(|t| t.kind == Kind::Picture(Video::Wmv3) && t.extra.is_empty()) {
                return Err(Error::Unsupported("video"));
            }
            // the way that every console has, as long as it is fast enough
            let (mut limit, mut plan) = plain(info, new, force);
            if new && matches!(limit.plan, Plan::Skip | Plan::Refuse) {
                let chip = info.plan(true, true);
                if chip.plan == Plan::Mvd || force && info.for_chip() {
                    if lamp.open(info, Plan::Mvd).is_ok() {
                        (limit, plan) = (chip, Some(Plan::Mvd));
                    }
                    note(&link, &mut lamp);
                } else if limit.plan == Plan::Refuse {
                    limit = chip;
                }
            }
            if plan.is_none() && !info.video().is_some_and(Video::software) {
                return Err(Error::Unsupported("video"));
            }
            if limit.half && plan.is_some_and(|p| p != Plan::Mvd) {
                film.halve();
            }
            let about = about(film.info(), limit);
            let Some(plan) = plan else { return Ok((None, about)) };
            if plan != Plan::Mvd {
                lamp.open(film.info(), plan)?;
            }
            Ok((Some((film, plan)), about))
        });
        let (state, about, film) = match opened {
            Ok((Some(f), a)) => (State::Runs, Some(a), Some(f)),
            Ok((None, a)) => (State::Heavy, Some(a), None),
            Err(e) => (State::Failed(e), None, None),
        };
        tell(&link, state, about);
        let (film, plan) = film?;
        let info = film.info();
        let pictures = info.tracks.iter().position(|t| matches!(t.kind, Kind::Picture(_)))?;
        let alone = info.video().is_some_and(Video::alone);
        let (n, d) = info.fps;
        let span = if n == 0 { 40_000 } else { (d as i64 * 1_000_000 / n as i64).clamp(8_000, 1_000_000) };
        let light = (plan == Plan::Skip) as u8;
        lamp.skip(light);
        let mut reel = Reel {
            link,
            film,
            lamp,
            pictures,
            alone,
            span,
            wish: Wish::default(),
            ahead: VecDeque::new(),
            bytes: 0,
            most,
            old: Vec::new(),
            hand: None,
            wet: None,
            right: false,
            half: None,
            first: true,
            tail: false,
            some: false,
            end: (false, false),
            skip: light,
            light,
            last: i64::MIN / 2,
            force,
            again: None,
            over: false,
        };
        reel.film.want(reel.pictures());
        Some(reel)
    }
    /// Whoever looks at the slots holds them for a moment only, but that may be a thread behind this one.
    fn slot(&self, f: impl FnOnce(&mut [Slot; SLOTS]) -> Option<usize>) -> Option<usize> {
        f(&mut *self.link.slots.get()?)
    }
    pub fn step(&mut self) -> Step {
        match self.go() {
            Ok(step) => step,
            Err(e) => {
                let e = if note(&self.link, &mut self.lamp) {
                    match self.other_way() {
                        Ok(()) => return Step::Did,
                        Err(e) => e,
                    }
                } else {
                    e
                };
                tell(&self.link, State::Failed(e), None);
                Step::Wait(1000)
            }
        }
    }
    /// The video chip has failed: on with the decoder, from the next whole picture that has been read already, else from the last
    /// one before the present place.
    fn other_way(&mut self) -> Res<()> {
        if !self.film.info().video().is_some_and(Video::software) {
            self.over = true;
            return Err(Error::Unsupported("video"));
        }
        let (limit, plan) = plain(self.film.info(), true, self.force);
        let about = Some(about(self.film.info(), limit));
        let Some(plan) = plan else {
            self.over = true;
            tell(&self.link, State::Heavy, about);
            return Ok(());
        };
        self.lamp.open(self.film.info(), plan)?;
        self.light = (plan == Plan::Skip) as u8;
        self.skip = self.light;
        self.lamp.skip(self.light);
        self.hand = None;
        let key = self.ahead.iter().position(|(p, _)| p.key && p.track == self.pictures);
        match key.filter(|_| !self.first) {
            Some(n) => {
                for (_, data) in self.ahead.drain(..n) {
                    self.bytes -= data.len();
                    self.old.push(data);
                }
            }
            None if self.first => self.again = Some(self.wish.to),
            None => self.again = Some(self.link.now.load(Relaxed) as i64 * 1000),
        }
        Ok(())
    }
    fn go(&mut self) -> Res<Step> {
        if self.over {
            return Ok(Step::Wait(1000));
        }
        if self.link.no.load(Acquire) != self.wish.no || self.again.is_some() {
            return self.turn();
        }
        if self.wish.no == 0 {
            return Ok(Step::Wait(10));
        }
        if let Some((slot, pts, right)) = self.wet {
            if self.lamp.painted()? {
                let deep = self.film.info().other.is_some() && self.link.deep.load(Relaxed);
                let both = self.half.take_if(|h| h.0 == slot).is_some();
                if deep && !both {
                    (self.wet, self.half) = (None, Some((slot, pts, right)));
                } else if self.ready(slot, pts, both) {
                    self.wet = None;
                } else {
                    self.half = both.then_some((slot, pts, !right));
                    return Ok(Step::Wait(1));
                }
                return Ok(Step::Did);
            }
        }
        if let (Some((slot, pts, right)), None) = (self.half, self.wet) {
            if self.hand.is_none() {
                self.hand = self.lamp.next()?;
            }
            let fits = |p: i64, r: bool| r != right && p.abs_diff(pts) < self.span as u64 / 2;
            let comes = match (self.hand, self.ahead.front()) {
                (Some(p), _) => fits(p, self.right),
                (_, Some((p, _))) => fits(p.pts, p.track != self.pictures),
                _ => !self.end.0,
            };
            if !comes {
                // it stays alone
                let done = if right {
                    self.slot(|s| (s[slot] = Slot::Free, Some(slot)).1).is_some()
                } else {
                    self.ready(slot, pts, false)
                };
                if !done {
                    return Ok(Step::Wait(1));
                }
                self.half = None;
                return Ok(Step::Did);
            }
            if self.hand.is_some() {
                if self.lamp.paint(slot, self.right)? {
                    (self.wet, self.hand) = (Some((slot, pts, self.right)), None);
                    return Ok(Step::Did);
                }
                return Ok(Step::Wait(1));
            }
        }
        if let Some(pts) = self.hand {
            if self.wet.is_some() {
                return self.read(1);
            }
            let now = self.link.now.load(Relaxed) as i64 * 1000;
            // Near the end there may be no following picture to round to.
            let near = if self.wish.near {
                NEAR
            } else if self.film.info().duration.saturating_sub(self.wish.to) < self.span / 2 {
                self.span
            } else {
                self.span / 2
            };
            if self.first && pts.saturating_add(near) < self.wish.to {
                self.last = pts;
                self.hand = None; // on the way from the whole picture before the place to it
                return Ok(Step::Did);
            }
            let due = self.time(pts);
            if !self.first {
                if self.wish.near {
                    return self.read(20); // one is enough while somebody looks for the place
                }
                let late = now.saturating_sub(due);
                self.hurry(late);
                if self.too_late(due) {
                    self.hand = None;
                    return Ok(Step::Did);
                }
            }
            let Some(slot) = self.slot(|s| {
                let i = s.iter().position(|s| *s == Slot::Free)?;
                s[i] = Slot::Wet;
                Some(i)
            }) else {
                return self.read(4);
            };
            if self.lamp.paint(slot, self.right)? {
                (self.wet, self.hand) = (Some((slot, pts, self.right)), None);
                return Ok(Step::Did);
            }
            self.slot(|s| (s[slot] = Slot::Free, None).1);
            return Ok(Step::Wait(1));
        }
        self.hand = self.lamp.next()?;
        if self.hand.is_some() {
            self.some = true;
            if self.right && !self.alone && !self.link.deep.load(Relaxed) {
                self.hand = None; // it was needed only to make the next one out of it
            }
            return Ok(Step::Did);
        }
        match self.ahead.pop_front() {
            Some((p, data))
                if p.track != self.pictures && self.alone && !self.link.deep.load(Relaxed)
                    || self.alone && !self.first && self.half.is_none() && self.too_late(self.time(p.pts)) =>
            {
                self.bytes -= data.len();
                self.old.push(data);
                Ok(Step::Did)
            }
            Some((p, data)) => {
                let taken = match self.lamp.send(&data, p.pts) {
                    Ok(taken) => taken,
                    Err(_) if note(&self.link, &mut self.lamp) => {
                        self.ahead.push_front((p, data));
                        self.other_way()?;
                        return Ok(Step::Did);
                    }
                    // a broken packet is lost, not the film
                    Err(_) => true,
                };
                if taken {
                    self.right = p.track != self.pictures;
                    self.bytes -= data.len();
                    self.old.push(data);
                } else {
                    self.ahead.push_front((p, data));
                }
                Ok(Step::Did)
            }
            None if self.end.1 && !self.some => Err(BAD),
            // The last sound or even the declared length may be well beyond the last picture.
            // Re-read that picture without moving the sound clock. A damaged index gets just one retry.
            None if self.end.1 && self.first && self.wet.is_none() && self.last >= 0 && !self.tail => {
                self.tail = true;
                self.again = Some(self.last);
                Ok(Step::Did)
            }
            None if self.end.1 => {
                if self.wet.is_none() {
                    tell(&self.link, State::Over, None);
                }
                Ok(Step::Wait(if self.wet.is_some() { 1 } else { 30 }))
            }
            None if self.end.0 => {
                self.end.1 = true;
                self.lamp.send(&[], 0)?;
                Ok(Step::Did)
            }
            None => self.read(0),
        }
    }
    /// Only after reordering and matching eyes. Follow the nominal rate across a broken timestamp until the file catches up.
    fn time(&self, pts: i64) -> i64 {
        let now = self.link.now.load(Relaxed) as i64 * 1000;
        if self.first {
            return if pts > self.wish.to + GAP { self.wish.to } else { pts };
        }
        if pts <= self.last || pts > self.last.max(now) + GAP {
            return (self.last + self.span).max(now);
        }
        pts
    }
    /// The picture in this place can be seen. False: somebody else is at the slots.
    fn ready(&mut self, slot: usize, pts: i64, both: bool) -> bool {
        let pts = self.time(pts);
        let no = self.wish.no;
        self.link.two[slot].store(both, Relaxed);
        let done = self.slot(|s| (s[slot] = Slot::Ready(no, pts), Some(slot)).1).is_some();
        if done {
            (self.first, self.last) = (false, pts);
        }
        done
    }
    /// The tracks with pictures
    fn pictures(&self) -> u16 {
        1 << self.pictures | self.film.info().other.map_or(0, |i| 1 << i)
    }
    /// Nobody would see it any more. One is shown now and then, however late all of them are.
    fn too_late(&self, pts: i64) -> bool {
        let late = (self.link.now.load(Relaxed) as i64 * 1000).saturating_sub(pts);
        let lost = late > self.span && pts.saturating_sub(self.last) < AT_LEAST as i64 * 1000;
        self.link.lost.fetch_add(lost as u32, Relaxed);
        lost
    }
    /// How much is left out, by how late the pictures are
    fn hurry(&mut self, late: i64) {
        let how = match self.skip {
            _ if late > FAR => 2,
            2 if late > self.span => 2,
            _ if late > 3 * self.span => 1,
            _ if late < -self.span => self.light,
            how => how.min(1),
        };
        if how != self.skip {
            self.skip = how;
            self.lamp.skip(how);
        }
    }
    /// Somebody wants another place.
    fn turn(&mut self) -> Res<Step> {
        if self.wet.is_some() {
            if !self.lamp.painted()? {
                return Ok(Step::Wait(1));
            }
            self.wet = None;
        }
        let Some(mut wish) = self.link.wish.get().map(|w| *w) else { return Ok(Step::Wait(1)) };
        if let Some(to) = self.again.filter(|_| wish.no == self.wish.no) {
            wish.to = to;
        }
        let Some(mut slots) = self.link.slots.get() else { return Ok(Step::Wait(1)) };
        slots.iter_mut().filter(|s| **s != Slot::Front).for_each(|s| *s = Slot::Free);
        drop(slots);
        self.old.extend(self.ahead.drain(..).map(|p| p.1));
        self.old.truncate(16);
        (self.bytes, self.hand, self.half, self.first, self.end) = (0, None, None, true, (false, false));
        self.lamp.flush();
        if self.skip != self.light {
            self.skip = self.light;
            self.lamp.skip(self.light);
        }
        let words = self.film.info().tracks.iter().enumerate().filter(|t| matches!(t.1.kind, Kind::Words(_)));
        let words = wish.words.checked_sub(1).and_then(|n| words.map(|t| t.0).nth(n));
        self.film.want(self.pictures() | words.map_or(0, |i| 1 << i));
        if let Some(mut w) = self.link.words.get() {
            *w = Words::default();
        }
        self.film.seek(wish.to)?;
        if wish.no != self.wish.no {
            self.tail = false;
        }
        (self.wish, self.again) = (wish, None);
        self.last = i64::MIN / 2;
        tell(&self.link, State::Runs, None);
        self.link.turned.store(wish.no, Release);
        Ok(Step::Did)
    }
    /// One packet more, or rest for so long when enough of them are there.
    fn read(&mut self, rest: u32) -> Res<Step> {
        if self.end.0 || self.bytes >= self.most || self.ahead.len() >= 400 || self.wish.near && self.ahead.len() > 8 {
            return Ok(Step::Wait(rest.max(1)));
        }
        let mut data = self.old.pop().unwrap_or_default();
        match self.film.packet(&mut data)? {
            Some(p) if p.track == self.pictures || self.film.info().other == Some(p.track) => {
                self.bytes += data.len();
                self.ahead.push_back((p, data));
            }
            Some(p) => {
                if let (Some(mut w), Kind::Words(kind)) = (self.link.words.get(), self.film.info().tracks[p.track].kind)
                {
                    _ = w.embedded(kind, p, &data);
                }
                self.old.push(data);
            }
            None => self.end.0 = true,
        }
        Ok(Step::Did)
    }
}
/// The source of a file on the card
pub type FromCard<L> = Reel<Box<dyn Source>, L>;
