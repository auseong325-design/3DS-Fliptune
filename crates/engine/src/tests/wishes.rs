// SPDX-License-Identifier: MIT
//! Anybody wishes anything at any moment, and the four parts run in any order: what is heard has to follow a simple model.
use super::*;
use alloc::collections::VecDeque;
use core::sync::atomic::AtomicU32;
use ft_base::Rng;

/// What there is to be heard of a song, in decoded frames
#[derive(Clone, Debug)]
struct Line {
    id: u32,
    first: u64,
    end: u64,
    piece: Option<(u64, u64)>,
    /// Silent
    broken: core::ops::Range<u64>,
    /// The next frame
    next: u64,
    begun: bool,
    /// Or nothing of it is heard: that depends on whether the engine knows by now where the song ends
    maybe: bool,
}
impl Line {
    fn new(id: u32, from_ms: u32, piece: Option<(u32, u32)>) -> Self {
        let t = tape(id);
        let first = t.start as u64;
        let end = first + t.frames;
        let at = |ms: u32| (first + ms as u64 * 48).min(if t.guess.is_some() { u64::MAX } else { end });
        let mut next = at(from_ms);
        let mut piece = piece.map(|(a, b)| (at(a), at(b))).filter(|p| p.1 > p.0 && p.1 > next);
        let mut heard = end;
        if let Some((n, _)) = t.tear {
            heard = (n * t.packet as u64).clamp(first, end);
            piece = piece.filter(|p| p.1 <= heard); // it breaks off before it can go back
        }
        if t.no_open.is_some() || t.no_decoder {
            heard = first;
        }
        // What the end of the song has left of it is too short to go round. Whoever begins behind the end of a song whose length
        // nobody knows may hear it once.
        let cut = piece.take_if(|p| p.1.min(heard) < p.0 + 2400);
        let maybe = cut.is_some_and(|p| t.guess.is_some() && next >= heard && p.0 < heard);
        if let Some(p) = cut.filter(|_| maybe) {
            next = p.0;
        }
        let broken = t.broken.start * t.packet as u64..t.broken.end * t.packet as u64;
        if piece.is_some_and(|p| broken.start <= p.0 && p.1 <= broken.end) {
            piece = None; // nothing in it can be heard: given up
            heard = broken.start.max(first);
        }
        let mut l = Line { id, first, end: heard, piece, broken, next, begun: false, maybe };
        l.settle();
        l
    }
    /// Goes on to the next frame that can be heard.
    fn settle(&mut self) {
        let until = self.piece.map_or(self.end, |p| p.1.min(self.end));
        for _ in 0..2 {
            if self.broken.contains(&self.next) {
                self.next = self.broken.end;
            }
            if self.next >= until {
                let Some((a, _)) = self.piece.filter(|p| p.0 < self.end) else { return };
                self.next = a;
            }
        }
    }
    fn over(&self) -> bool {
        self.next >= self.end || self.maybe && !self.begun
    }
    /// Is this the frame that has to come next?
    fn on(&mut self, (id, at): (u32, u64)) -> bool {
        let ok = id == self.id && at == self.next && at < self.end;
        if ok {
            self.begun = true;
            self.next += 1;
            self.settle();
        }
        ok
    }
}
/// The follower is decided at most so many frames ahead: one call of `fill`, one block, and what is kept in hand
const AHEAD: u64 = 1024 + 256 + 384;

fn hopeless(id: u32) -> bool {
    matches!(id % 16, 1 | 2)
}
/// Every number is a song of its own.
fn tape(id: u32) -> Tape {
    let mut r = Rng::new(id);
    let frames = [1, 100, 5_000, 30_000, 100_000, 200_000][r.below(6) as usize] + r.below(3_000) as u64;
    let start = r.below(3_000);
    let mut t = Tape { frames, start, packet: 200 + r.below(3_000), warm: r.below(3) as u64, ..Default::default() };
    match id % 16 {
        1 => t.no_open = Some(Error::Missing),
        2 => t.no_decoder = true,
        3 => t.tear = Some((r.below(40) as u64, Error::Bad("made up"))),
        4 => {
            let b = 2 + r.below(20) as u64;
            t.broken = b..b + 1 + r.below(4) as u64;
        }
        5 => t.guess = Some(t.frames * 2 / 3),
        _ => {}
    }
    t
}

/// What may still be heard after a jump: for so many frames, and it may go on to one of these
struct Old {
    line: Line,
    left: u32,
    named: Vec<u32>,
}
struct Ear {
    d: Desk,
    r: Rng,
    ids: u32,
    line: Option<Line>,
    old: Option<Old>,
    piece: Option<(u32, u32)>,
    run: bool,
    /// Frames that may still come after a pause
    fade: u32,
    /// To be cut before the next frame, unless it goes on before that
    cut: bool,
    follow: Option<u32>,
    /// Followers that were replaced, and how many frames had been heard then
    recent: Vec<(u64, u32)>,
    count: u32,
    /// These began to sound, and `Began` has to come for them in this order
    told: VecDeque<u32>,
    /// Nothing was heard or told of the present song so far
    fresh: bool,
    /// It was at its end before the last jump, so it may have begun in silence
    mute: bool,
    /// What still came of the old sound was also what the new one begins with. Nobody can tell them apart: this is the new one,
    /// if that was it
    twin: Option<Line>,
    checked: u64,
    log: VecDeque<String>,
    /// With `FT_HEAR` set the log says also what was heard: the first and the last frame of a stretch
    says: Option<((u32, u64), (u32, u64))>,
    talks: bool,
}
use std::string::String;
impl Ear {
    fn new(seed: u32) -> Self {
        let mut r = Rng::new(seed);
        let c = Config {
            packed: [5_000, 20_000, 60_000, 300_000][r.below(4) as usize],
            ready_ms: 100 + r.below(1500),
            start_ms: r.below(300),
            out: OUT,
        };
        Ear {
            d: Desk::with(c, []),
            r,
            ids: 0,
            line: None,
            old: None,
            piece: None,
            run: false,
            fade: 0,
            cut: false,
            follow: None,
            recent: vec![],
            count: 0,
            told: VecDeque::new(),
            fresh: false,
            mute: false,
            twin: None,
            checked: 0,
            log: VecDeque::new(),
            says: None,
            talks: std::env::var_os("FT_HEAR").is_some(),
        }
    }
    fn note(&mut self, s: String) {
        self.log.push_back(format!("{}: {s}", self.count));
        if self.log.len() > 30 {
            self.log.pop_front();
        }
    }
    fn song(&mut self) -> Track {
        self.ids += 1;
        let id = self.ids * 16 + self.r.below(16);
        self.d.card.tapes.lock().unwrap().insert(id, tape(id));
        Track { measure: id % 2 == 0, ..track(id) }
    }
    /// After this wish another sound has to begin. The old one may have gone on to one of `named` before.
    fn jump(&mut self, new: Option<Line>, named: Vec<u32>) {
        self.mute = self.line.as_ref().is_some_and(|l| l.over() || self.mute);
        if let Some(line) = self.line.take().filter(|l| l.begun) {
            self.old = Some(Old { line, left: if self.run { FADE } else { self.fade }, named });
        }
        self.line = new;
        self.twin = None;
    }
    /// The follower, and those that were it a moment ago
    fn named(&self) -> Vec<u32> {
        self.recent.iter().map(|r| r.1).chain(self.follow).collect()
    }
    /// The same song from another place. The engine knows whether that is the follower already.
    fn again(&mut self, from: u32, piece: Option<(u32, u32)>) {
        let id = self.d.e.control.now().id;
        let other = self.line.as_ref().is_some_and(|l| l.id != id);
        if other {
            self.passed(id);
        }
        self.piece = piece;
        self.jump(Some(Line::new(id, from, piece)), if other { vec![id] } else { vec![] });
    }
    fn passed(&mut self, id: u32) {
        let known = self.follow == Some(id) || self.recent.iter().any(|r| r.1 == id);
        assert!(known, "{id} follows, but {:?} {:?} was named", self.follow, self.recent);
        let ends = self.line.as_ref().is_some_and(|l| l.over() || l.next + AHEAD >= l.end);
        assert!(ends, "{id} too early: {:?}", self.line);
        self.follow.take_if(|f| *f == id);
        self.recent.retain(|r| r.1 != id);
        // the song before may have had nothing to hear
        self.told.extend(self.line.as_ref().filter(|l| self.fresh && !hopeless(l.id)).map(|l| l.id));
        self.fresh = true;
    }
    fn wish(&mut self) {
        let here = self.line.as_ref().map_or(0, |l| (l.next - l.first) as u32 / 48);
        let ms = match self.r.below(3) {
            0 => self.r.below(4_500),
            1 => (here + self.r.below(400)).saturating_sub(200),
            // close to the end, where everything happens at once
            _ => self.line.as_ref().map_or(0, |l| ((l.end - l.first) / 48) as u32).saturating_sub(self.r.below(300)),
        };
        let k = self.r.below(100);
        match k {
            0..12 => {
                let t = self.song();
                let run = self.r.below(4) > 0;
                let ms = if self.r.below(2) == 0 { 0 } else { ms };
                self.note(format!("play {} {ms} {run}", t.id));
                self.d.e.control.play(t.clone(), ms, run);
                self.cut &= !run;
                self.jump(Some(Line::new(t.id, ms, None)), self.named());
                self.piece = None;
                self.follow = None;
                self.recent.clear();
                self.told.clear();
                self.mute = false;
                (self.run, self.fade, self.fresh) = (run, 0, true);
            }
            12..14 => {
                self.note("stop".into());
                self.d.e.control.stop();
                self.jump(None, self.named());
                self.follow = None;
                self.recent.clear();
                self.told.clear();
                (self.run, self.fade) = (false, 0);
            }
            14..20 => self.d.e.control.volume(self.r.unit()),
            _ if self.line.is_none() => {
                // nothing to wish for
                self.d.e.control.seek(ms);
                self.d.e.control.resume();
                self.d.e.control.follow(Some(track(1)));
                self.d.e.control.ab(Some((0, 100)));
            }
            20..50 => {
                let t = (self.r.below(8) > 0).then(|| self.song());
                let id = t.as_ref().map(|t| t.id);
                self.note(format!("follow {id:?}, was {:?}", self.follow));
                self.d.e.control.follow(t);
                if let Some(f) = self.follow.take() {
                    self.recent.push((self.checked, f));
                }
                self.follow = id;
            }
            50..65 => {
                self.d.e.control.seek(ms);
                self.note(format!("seek {ms}"));
                let same = self.line.as_ref().is_some_and(|l| l.id == self.d.e.control.now().id);
                self.again(ms, self.piece.filter(|_| same));
            }
            65..75 => {
                let piece = (self.r.below(3) > 0).then(|| (ms, ms + 50 + self.r.below(800)));
                let repeats = self.line.as_ref().is_some_and(|l| l.piece.is_some());
                if piece.is_none() && !repeats {
                    if self.piece.is_none() {
                        self.d.e.control.ab(None); // nothing to do
                    }
                    return;
                }
                let same = self.d.e.control.piece() == piece;
                self.d.e.control.ab(piece);
                if same || self.d.e.control.piece() != piece {
                    return; // it has it already, or it was meant for the song before
                }
                let from = self.d.e.control.now().ms;
                self.note(format!("ab {piece:?} from {from}"));
                assert!(piece.is_none_or(|(a, b)| (a..b).contains(&from)));
                self.again(from, piece);
            }
            75..85 => {
                self.note("pause".into());
                self.d.e.control.pause();
                self.fade = if self.run { FADE } else { self.fade };
                self.run = false;
            }
            85..90 => {
                self.note("cut".into());
                self.d.e.control.cut();
                self.cut = true;
            }
            _ => {
                self.note("resume".into());
                self.d.e.control.resume();
                (self.run, self.cut) = (true, false);
            }
        }
    }
    fn hear(&mut self, f: Frame) {
        self.count += 1;
        if core::mem::take(&mut self.cut) {
            (self.run, self.fade, self.old) = (false, 0, None);
        }
        let left = self.fade;
        if !self.run {
            self.fade = left.saturating_sub(1);
        }
        let mut old = self.old.take().filter(|o| o.left > 0);
        if let Some(o) = &mut old {
            o.left -= 1;
        }
        if f == [0.0; 2] {
            self.old = old;
            return;
        }
        self.checked += 1;
        let c = code(f);
        if self.talks {
            match &mut self.says {
                Some((_, last)) if (last.0, last.1 + 1) == c => *last = c,
                s => {
                    let was = s.replace((c, c));
                    self.note(format!("heard {was:?}, now {c:?}; {:?}, follow {:?}", self.line, self.follow));
                }
            }
        }
        if !self.line.as_ref().is_some_and(|l| l.begun) {
            if let Some(o) = &mut old {
                if o.line.on(c)
                    || o.line.over() && o.named.contains(&c.0) && {
                        o.named.retain(|n| *n != c.0);
                        o.line = Line::new(c.0, 0, None);
                        o.line.on(c)
                    }
                {
                    self.old = old;
                    self.twin =
                        self.twin.take().into_iter().chain(self.line.clone()).find_map(|mut l| l.on(c).then_some(l));
                    return;
                }
            }
        }
        assert!(self.run || left > 0, "{c:?}, and nobody wants a sound");
        let Some(l) = &mut self.line else { panic!("{c:?} out of nowhere") };
        let mut on = l.on(c);
        if let Some(mut t) = self.twin.take().filter(|_| !on) {
            on = t.on(c);
            // when it goes on with neither, the one that can be at its end was it (seed 8474: nothing was heard of the new one)
            if on || !l.over() {
                *l = t;
            }
        }
        if !on {
            assert!(l.over(), "{c:?} instead of {l:?}");
            self.passed(c.0);
            let mut l = Line::new(c.0, 0, None);
            assert!(l.on(c), "{c:?} instead of {l:?}");
            self.line = Some(l);
            self.piece = None;
        }
        if core::mem::take(&mut self.fresh) {
            self.told.push_back(c.0);
        }
    }
    /// The present song has nothing more to say, or had already said it when the old one was still to be heard.
    fn silent(&self, id: u32) -> bool {
        self.line.iter().chain(&self.twin).any(|l| l.id == id && l.over())
    }
    /// The next `n` frames. False: the output may rest.
    fn fill(&mut self, n: usize) -> bool {
        let (mut x, mut y) = (vec![[0i16; 2]; n], vec![[0.0; 2]; n]);
        let busy = self.d.e.voice.fill(&mut x);
        self.d.e.control.heard(&mut y);
        let last = y.iter().rposition(|f| *f != [0.0; 2]);
        assert!(busy || last.is_none() && !self.d.e.voice.expects());
        y.iter().for_each(|f| self.hear(*f));
        self.recent.retain(|r| self.checked - r.0 <= AHEAD || Line::new(r.1, 0, None).over());
        let now = self.d.e.control.now();
        if let (Some(l), Some(i), State::Playing) = (self.line.as_ref().filter(|l| l.begun), last, now.state) {
            let ms = l.next.saturating_sub(l.first) / 48;
            let slack = (n - i) as u64 / 48 + 2;
            // at a seam the next frame is somewhere else already
            let seam = l.piece.is_some() || !l.broken.is_empty();
            assert!(now.id == l.id && (seam || (now.ms as u64).abs_diff(ms) <= slack), "{now:?}, but {ms} of {l:?}");
        }
        busy
    }
    fn poll(&mut self) {
        while let Some(e) = self.d.e.control.poll() {
            self.note(format!("{e:?}"));
            match e {
                Event::Began { id } if self.told.front() == Some(&id) => _ = self.told.pop_front(),
                // a song of which nothing could be heard begins as well
                Event::Began { id } => {
                    assert!(!hopeless(id));
                    let l = Line::new(id, 0, None);
                    let now = self.line.as_ref().map_or(0, |l| l.id);
                    if now > id {
                        // it had nothing to hear, and the one that was named after it has begun as well
                        assert!(l.over() && self.recent.iter().any(|r| r.1 == id), "{id} began");
                        self.recent.retain(|r| r.1 != id);
                        continue;
                    }
                    if now != id {
                        self.passed(id);
                        assert!(l.over(), "{id} began, but {:?}", self.told);
                        self.line = Some(l);
                        self.piece = None;
                    } else {
                        let begun = self.line.as_ref().is_some_and(|l| l.begun);
                        let quiet = !begun && self.silent(id) || self.twin.as_ref().is_some_and(|t| t.id == id);
                        assert!(self.fresh && (quiet || self.mute), "{:?}", self.line);
                    }
                    self.fresh = false;
                }
                Event::Loud { id, is } => assert!(id % 2 == 0 && is.lufs < 3.0 && is.peak < 1.1, "{id}: {is:?}"),
                Event::Finished { id } => {
                    assert!(self.silent(id), "{:?}", self.line);
                    assert!(self.follow.is_none(), "{:?} was to follow", self.follow);
                    self.line = None;
                    self.run = false;
                }
                Event::Failed { id, .. } => {
                    assert!(matches!(id % 16, 1..=4), "{id} failed");
                    self.follow.take_if(|f| *f == id);
                    // if `Began` has not come by now, it never will
                    self.told.retain(|t| *t != id);
                    self.fresh &= self.line.as_ref().is_none_or(|l| l.id != id);
                }
                Event::Length { id, .. } => assert!(id % 16 == 5, "{id}"),
                Event::Dry { .. } => {}
            }
        }
    }
    /// Everybody has time: now the sound has to come.
    fn calm(&mut self) {
        let (mut loud, mut rests) = (0, false);
        let mut rounds = 200;
        while rounds > 0 {
            rounds -= 1;
            self.d.ms += 5;
            self.d.work();
            let before = self.checked;
            rests &= !self.d.bells.voice.swap(false, SeqCst);
            rests = rests || !self.fill(240);
            loud = if self.checked > before { 0 } else { loud + 1 };
            self.poll();
            if rounds == 0 && loud < 60 && self.line.as_ref().is_some_and(|l| l.over()) {
                rounds = 1; // it ends just now, perhaps with broken packets, and nobody could tell so far
            }
        }
        if let Some(l) = self.line.as_ref().filter(|l| self.run && !l.over()) {
            assert!(loud < 60, "nothing is heard of {l:?}");
        }
        assert!(self.told.is_empty(), "{:?} not told", self.told);
        if self.run {
            assert!(self.line.as_ref().is_some_and(|l| !l.over()), "over, but not told: {:?}", self.line);
        } else if self.line.as_ref().is_some_and(|l| !l.over() && l.broken.is_empty()) && self.r.below(2) == 0 {
            // whatever was wished for in the pause, it is ready
            self.note("resume at once".into());
            self.d.e.control.resume();
            (self.run, self.cut) = (true, false);
            let before = self.checked;
            self.fill(240);
            assert!(self.checked > before, "not ready: {:?}", self.line);
        }
    }
    fn anything(&mut self) {
        match self.r.below(20) {
            0..5 => (0..self.r.below(30)).for_each(|_| _ = self.d.e.feeder.step()),
            5..10 => (0..self.r.below(30)).for_each(|_| _ = self.d.e.cook.step()),
            10..17 => {
                let n = 1 + self.r.below(1024) as usize;
                _ = self.fill(n);
            }
            17 => self.poll(),
            // the card says no for a moment
            18 if self.r.below(20) == 0 => self.d.card.away.store(1 + self.r.below(3), Relaxed),
            _ if self.r.below(4) == 0 => self.wish(),
            _ => {}
        }
    }
}
fn play_around(seed: u32, steps: u32) -> u64 {
    let mut e = Ear::new(seed);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        for i in 0..steps {
            e.anything();
            if i % 2000 == 1999 {
                e.calm();
            }
        }
    }));
    if let Err(p) = r {
        println!("seed {seed}, frame {}", e.count);
        e.log.iter().for_each(|l| println!("  {l}"));
        std::panic::resume_unwind(p);
    }
    e.checked
}
#[test]
fn anybody_anything_anytime() {
    let checked: u64 = (0..20).map(|seed| play_around(seed, 20_000)).sum();
    println!("{checked} frames");
    assert!(checked > 10_000_000);
}
#[test]
#[ignore = "minutes"]
fn long_anybody_anything_anytime() {
    // FT_SEEDS=284 or 1000..5000: these instead
    let seeds = std::env::var("FT_SEEDS").unwrap_or("100..1000".into());
    let (from, to) = seeds.split_once("..").unwrap_or((&seeds, ""));
    let from: u32 = from.parse().unwrap();
    let to = to.parse().unwrap_or(from + 1);
    // five at once; one that fails does not keep the others from the rest
    let (next, bad) = (AtomicU32::new(from), AtomicU32::new(0));
    std::thread::scope(|s| {
        for _ in 0..5.min(to - from) {
            s.spawn(|| {
                while let Some(seed) = Some(next.fetch_add(1, Relaxed)).filter(|n| *n < to) {
                    _ = std::panic::catch_unwind(|| play_around(seed, 50_000)).map_err(|_| bad.fetch_add(1, Relaxed));
                }
            });
        }
    });
    assert_eq!(bad.into_inner(), 0, "lives that went wrong");
}
