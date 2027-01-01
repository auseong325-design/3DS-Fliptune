// SPDX-License-Identifier: MIT
use crate::packed::{self, Kind, Rec};
use crate::shared::HERE;
use crate::shared::{Plan, Shared};
use crate::{News, Opener, Patience, Track, Wake, LONGEST};
use alloc::{boxed::Box, sync::Arc};
use core::sync::atomic::Ordering::*;
use ft_base::{sync::Tx, Error, Res, Step};
use ft_media::{Codec, Demux, Stream};

/// Frame counts, not encoded bytes. Only TTA's fixed 256/245 s block needs
/// more space in the PCM buffer. The other two long formats decode in pieces.
fn packet_frames_fit(codec: Codec, rate: u32, channels: u8, frames: u32) -> bool {
    match codec {
        Codec::Ape | Codec::Mpc8 => (1..=1 << 20).contains(&frames),
        Codec::Tta if (1..=2).contains(&channels) && (1000..=192_000).contains(&rate) => frames == rate * 256 / 245,
        _ => (1..=LONGEST).contains(&frames),
    }
}

#[test]
fn only_a_real_tta_block_may_exceed_the_single_output_limit() {
    assert!(packet_frames_fit(Codec::Tta, 192_000, 2, 200_620));
    assert!(packet_frames_fit(Codec::Tta, 176_400, 1, 184_320));
    assert!(packet_frames_fit(Codec::Tta, 96_000, 2, 100_310));
    assert!(!packet_frames_fit(Codec::Tta, 192_000, 2, 200_621));
    assert!(!packet_frames_fit(Codec::Tta, 192_000, 6, 200_620));
    assert!(!packet_frames_fit(Codec::Tta, 384_000, 2, 401_240));
    assert!(!packet_frames_fit(Codec::WavPack, 192_000, 2, 160_000));
    assert!(!packet_frames_fit(Codec::Mp3, 44_100, 2, LONGEST + 1));
    assert!(!packet_frames_fit(Codec::Tta, 0, 2, 0));
    assert!(packet_frames_fit(Codec::Ape, 44_100, 2, 1 << 20));
}

/// What Cook has to know about a song before its packets
pub struct Start {
    pub turn: u32,
    /// Somebody wished for it: what came before it does not count
    pub jump: bool,
    /// The same number means the same open file, and the decoder can stay
    pub file: u32,
    /// Some formats verify complete packet history on a seek. Only those can
    /// resume after prefetching the next file closed the current demuxer.
    pub history_path: Option<Arc<str>>,
    /// `None`: it could not be opened
    pub stream: Option<Arc<Stream>>,
    /// Decoded position of its first frame, the zero of its clock
    pub first: u64,
    pub gain: f32,
    pub measure: bool,
}
struct File {
    track: Track,
    demux: Box<dyn Demux>,
    stream: Arc<Stream>,
    /// Nothing was read yet
    fresh: bool,
    /// Its length, when only the decoder could tell
    late: Option<u64>,
    /// There is something to find out about it while nothing is to be read
    study: bool,
}
/// The song that is being read. Positions are decoded ones, in frames.
struct Reading {
    first: u64,
    end: u64,
    /// The piece that is repeated
    piece: Option<(u64, u64)>,
    /// This run begins and ends here
    from: u64,
    until: u64,
    /// Up to here the time of the packets has been counted
    counted: u64,
    /// Runs begun since the last packet that can be heard
    silent: u32,
    /// The file is this many frames ahead of the packets already in hand. Control adds it to what it hears.
    moved: i64,
}
impl Reading {
    /// Runs and packets must use the same clock as the audio already in the ring.
    fn for_cook(&self, at: u64) -> u64 {
        if at == u64::MAX {
            at
        } else {
            at.saturating_add_signed(-self.moved)
        }
    }
}
/// Reads the card.
pub struct Feeder {
    sh: Arc<Shared>,
    wake: Arc<dyn Wake>,
    opener: Box<dyn Opener>,
    ring: packed::Tx,
    starts: [Option<Arc<Start>>; 2],
    news: Tx<(u32, News)>,
    plan: Option<Box<Plan>>,
    file: Option<File>,
    files: u32,
    /// The song that was begun last, and what is left of it to read
    turn: u32,
    reading: Option<Reading>,
    /// The card said no so many times in a row
    tries: u32,
    /// Packets since it last let others have their turn
    packets: u32,
}
/// Somebody wakes this part when there is something to do; this is only in case that gets lost.
const LONG: Step = Step::Wait(5000);
/// No room for a few bytes: Cook is on its way.
const SOON: Step = Step::Wait(20);
/// A card that has just woken up says no for a while.
const TRIES: u32 = 30;
/// Between two looks at what is not needed yet: others want the card and the processor as well.
const STUDY: Step = Step::Wait(15);
/// It may also have lost its contact, or be out. While more than so many milliseconds are in hand, nobody hears that: then
/// it is asked now and then, ten seconds long.
const PLENTY: u32 = 2000;
const LATER: Step = Step::Wait(500);
const LAST: u32 = TRIES + 20;
/// After so many the file is opened anew.
const ANEW: u32 = 5;
/// One read of the card can hold hundreds of small packets, and Feeder goes before the screens: after so many they get a turn.
const TURN: u32 = 64;
/// Frames of computed music that are named before its length is known
const AHEAD: u64 = 16 << 10;

impl Feeder {
    pub(crate) fn new(
        sh: Arc<Shared>,
        wake: Arc<dyn Wake>,
        mut opener: Box<dyn Opener>,
        ring: packed::Tx,
        news: Tx<(u32, News)>,
    ) -> Self {
        opener.heed(Patience(sh.clone()));
        Feeder {
            sh,
            wake,
            opener,
            ring,
            starts: [None, None],
            news,
            plan: None,
            file: None,
            files: 0,
            turn: 0,
            reading: None,
            tries: 0,
            packets: 0,
        }
    }
    /// Reads or parses a little: at most one read of the card (32 KB) in one step.
    pub fn step(&mut self) -> Step {
        if let Some(p) = self.sh.plan.take() {
            self.plan = Some(p);
            self.tries = 0;
        }
        let Some(p) = &self.plan else { return LONG };
        let (now, next) = (p.turn, p.next.as_ref().map_or(0, |n| n.0));
        let more = p.now.is_some() && now.max(next) > self.turn;
        // What was read last is not wanted any more: a jump, or another follower
        if self.turn != now && self.turn != next {
            if self.ring.take_back(self.turn) {
                self.reading = None;
            } else if self.reading.is_some() && !self.finish(false) {
                return SOON;
            }
            // of a song that nobody means any more the file is closed: it may be about to get another name
            let p = self.plan.iter();
            let mut meant = p.flat_map(|p| p.now.iter().map(|w| &w.track).chain(p.next.iter().map(|n| &n.1)));
            if self.file.as_ref().is_some_and(|f| !meant.any(|t| t.path == f.track.path)) {
                self.file = None;
                if self.plan.as_ref().is_some_and(|p| p.now.is_none() && p.next.is_none()) {
                    self.opener.forget();
                }
            }
        }
        if self.reading.is_some() {
            self.read()
        } else if more {
            self.begin()
        } else {
            LONG
        }
    }
    fn tell(&mut self, n: News) {
        // Control empties this queue before every wish, and one wish makes only a few of these
        let _ = self.news.put((self.turn, n));
        self.wake.main();
    }
    /// Writes the end of the song; `whole`: the end of the file. False: no room for it yet.
    fn finish(&mut self, whole: bool) -> bool {
        let ok = self.ring.note(Kind::End, self.turn, whole as u64, 0);
        if ok {
            self.reading = None;
            self.wake.cook();
        }
        ok
    }
    /// The wanted song if it was not begun yet, else the follower
    fn begin(&mut self) -> Step {
        let Some(p) = self.plan.take() else { return LONG };
        let step = match (&p.now, &p.next) {
            (Some(w), _) if p.turn > self.turn => self.start(p.turn, &w.track, w.from_ms, w.piece, true),
            (_, Some((turn, t))) => self.start(*turn, t, 0, None, false),
            _ => Step::Did,
        };
        self.plan = Some(p);
        step
    }
    /// The card said no. When is it worth another try?
    fn again(&mut self, jump: bool) -> Option<Step> {
        self.tries += 1;
        match self.tries {
            0..TRIES => Some(SOON),
            TRIES..LAST if !jump && self.ring.ms() > PLENTY => Some(LATER),
            _ => {
                self.tries = 0;
                None
            }
        }
    }
    /// The same in the middle of a song, whose file may have to be opened anew
    fn once_more(&mut self, e: &Error) -> Option<Step> {
        let Error::Io(_) = e else { return None };
        let wait = self.again(false)?;
        if self.tries.is_multiple_of(ANEW) || wait == LATER {
            self.reopen();
        }
        Some(wait)
    }
    /// Does nothing while there is no room or no answer.
    fn start(&mut self, turn: u32, t: &Track, from_ms: u32, piece: Option<(u32, u32)>, jump: bool) -> Step {
        // asked first, because opening takes long
        if self.ring.room(0).is_none() {
            return SOON;
        }
        self.sh.opening.store(turn, Relaxed);
        let opened = self.open(t, from_ms, piece);
        self.sh.opening.store(0, Relaxed);
        self.sh.opened.store(HERE, Relaxed);
        if let Err(Error::Stopped) = opened {
            self.file = None;
            return SOON; // the plan with the new wish is on its way
        }
        if let Err(Error::Io(_)) = opened {
            if let Some(wait) = self.again(jump) {
                return wait;
            }
        }
        (self.turn, self.tries) = (turn, 0);
        let (stream, r, from) = match opened {
            Ok((r, from)) => (self.file.as_ref().map(|f| f.stream.clone()), r, from),
            Err(e) => {
                self.file = None;
                self.tell(News::Hopeless(e));
                if !jump {
                    return Step::Did; // Control takes it back
                }
                (None, Reading { first: 0, end: 0, piece: None, from: 0, until: 0, counted: 0, silent: 1, moved: 0 }, 0)
            }
        };
        if let Some(s) = &stream {
            let sure = r.end < u64::MAX;
            let frames = if sure { r.end - r.first } else { s.length().saturating_sub(r.first - s.start as u64) };
            self.tell(News::Length((frames as u128 * 1000 / s.rate as u128) as u32, sure));
            use crate::AudioPath;
            let path = match s.codec {
                Codec::WavPack if s.extra.as_slice() == b"WVC" => AudioPath::Corrected,
                Codec::WavPack => AudioPath::Wv,
                Codec::Xll => AudioPath::Xll,
                Codec::Dts => AudioPath::DtsCore,
                Codec::DsdMsbfPlanar if s.extra.starts_with(b"DST1") => AudioPath::Dst,
                Codec::Lc3 if s.extra.first() == Some(&1) => AudioPath::Lc3Hr,
                _ => AudioPath::Usual,
            };
            let share = s.work();
            if share.is_some() || path != AudioPath::Usual {
                self.tell(News::Work(share, s.codec == Codec::Render && s.new_only(), path));
            }
        }
        let history_path = stream.as_ref().filter(|s| s.codec == Codec::Usac).map(|_| t.path.clone());
        let s = Start {
            turn,
            jump,
            file: self.files,
            history_path,
            stream,
            first: r.first,
            gain: t.gain,
            measure: t.measure,
        };
        // no more than two are alive
        if self.starts[0].as_ref().is_none_or(|s| self.sh.dead(s.turn)) {
            self.starts.swap(0, 1);
        }
        self.starts[1] = Some(Arc::new(s));
        self.sh.starts.post(Box::new(self.starts.clone()));
        self.ring.start(turn, from, r.until); // room was there
        self.reading = Some(r);
        self.wake.cook();
        Step::Did
    }
    /// Opens the file, unless it is open already, and goes to the place. Returns the decoded position to begin at.
    fn open(&mut self, t: &Track, from_ms: u32, piece: Option<(u32, u32)>) -> Res<(Reading, u64)> {
        if self.file.as_ref().is_none_or(|f| f.track.path != t.path) {
            self.file = None; // gives its memory back first
            let demux = self.opener.open(t)?;
            let s = demux.stream();
            if s.rate < 1000 || !ft_media::valid_rate(s.codec, s.rate) {
                return Err(Error::Bad("sample rate"));
            }
            if s.packet_bytes as usize > self.ring.longest()
                || !packet_frames_fit(s.codec, s.rate, s.channels, s.packet_frames)
            {
                return Err(Error::TooBig);
            }
            self.files += 1;
            let stream = Arc::new(s.clone());
            self.file = Some(File { track: t.clone(), demux, stream, fresh: true, late: None, study: true });
        }
        let Some(f) = &mut self.file else { return Err(Error::Missing) };
        let rate = f.stream.rate as u64;
        let start = f.stream.start as u64;
        let end = f.stream.frames.or(f.late).map_or(u64::MAX, |n| start.saturating_add(n));
        // CUE sheets count 75 parts of a second; rounding both sides down makes neighbours meet exactly
        let cue = |n: u32| (start + n as u64 * rate / 75).min(end);
        let (first, end) = t.part.map_or((start, end), |(a, b)| (cue(a), b.map_or(end, cue).max(cue(a))));
        let at = |ms: u32| (first + ms as u64 * rate / 1000).min(end);
        let piece = piece.map(|(a, b)| (at(a), at(b))).filter(|p| p.1 > p.0);
        let from = at(from_ms);
        let piece = piece.filter(|p| p.1 > from); // who jumps behind it wants to leave it
        let until = piece.map_or(end, |p| p.1);
        let counted = if f.fresh && from <= start { 0 } else { f.demux.seek(from)? };
        f.fresh = false;
        Ok((Reading { first, end, piece, from, until, counted, silent: 1, moved: 0 }, from))
    }
    fn read(&mut self) -> Step {
        let (Some(r), Some(f)) = (&mut self.reading, &mut self.file) else {
            // it could not be opened, or not be read any further
            return did(self.finish(false));
        };
        if self.sh.enough.load(Acquire) == self.turn {
            return did(self.finish(false));
        }
        if f.stream.codec == Codec::Render && f.late.is_none() {
            // The packets have no end of their own.
            if self.sh.sized.load(Acquire) == self.turn {
                let n = self.sh.length.load(Relaxed) as u64;
                f.late = Some(n);
                (r.end, r.until) = (r.end.min(n), r.until.min(n));
            } else if r.counted > r.from + AHEAD {
                return LONG; // Cook is about to tell
            }
        }
        if r.counted >= r.until {
            return self.over(); // what comes behind it need not even be readable
        }
        if self.sh.feeder_rests.load(Relaxed) && !self.ring.airy() {
            return self.study();
        }
        let Some(buf) = self.ring.room(f.stream.packet_bytes as usize) else {
            self.sh.note(|s| s.feeder_rests.store(true, Relaxed));
            // airy, and still not enough in one piece: more will be free soon
            return if self.ring.airy() { SOON } else { self.study() };
        };
        self.sh.feeder_rests.store(false, Relaxed);
        let most = buf.len();
        match f.demux.next(buf) {
            Ok(Some(p)) if p.at < r.until || p.warm_up => {
                self.tries = 0;
                let end = p.at.saturating_add(p.frames as u64);
                if !p.warm_up && (end > r.from || p.frames == 0) {
                    r.silent = 0;
                }
                let new = if p.warm_up { 0 } else { end.saturating_sub(r.counted).min(1 << 20) };
                r.counted = r.counted.max(end);
                self.ring.put(Rec {
                    at: r.for_cook(p.at),
                    until: 0,
                    turn: self.turn,
                    len: p.len.min(most) as u32,
                    frames: p.frames,
                    dur: (new * 16_000 / f.stream.rate as u64) as u32,
                    kind: Kind::Packet,
                    warm_up: p.warm_up,
                });
                if Shared::noted(&self.sh.cook_idle) {
                    self.wake.cook();
                }
                self.packets = (self.packets + 1) % TURN;
                if self.packets == 0 {
                    return Step::Wait(1);
                }
                Step::Did
            }
            Ok(_) => self.over(),
            Err(e) => {
                if let Some(wait) = self.once_more(&e) {
                    return wait;
                }
                let (Some(r), Some(f)) = (&self.reading, &self.file) else { return Step::Did };
                let ms = r.counted.saturating_sub(r.first) as u128 * 1000 / f.stream.rate as u128;
                self.file = None; // to be opened anew if somebody wants it again
                self.tell(News::Breaks(e, ms as u32));
                Step::Did
            }
        }
    }
    /// All that there is room for is read. Files that do not say where their frames lie are looked through meanwhile, slowly,
    /// so that the place shown becomes the one that is heard, and the next jump lands where it should.
    fn study(&mut self) -> Step {
        let (Some(r), Some(f)) = (&mut self.reading, &mut self.file) else { return LONG };
        // The ends of a repeated piece were chosen by ear, with the numbers as they are.
        if !f.study || r.piece.is_some() || self.ring.room(0).is_none() {
            return LONG;
        }
        let s = f.demux.study().unwrap_or_default(); // nobody needs it so much that the card would be asked again
        f.study = s.more;
        let (mut moved, mut length) = (None, None);
        if s.moved != 0 {
            r.moved += s.moved;
            (r.from, r.counted) = (r.from.saturating_add_signed(s.moved), r.counted.saturating_add_signed(s.moved));
            self.ring.note(Kind::Shift, self.turn, r.moved as u64, r.for_cook(r.until));
            let ms = r.moved as i128 * 1000 / f.stream.rate as i128;
            moved = Some(News::Moved(ms as i32));
        }
        if let Some(n) = s.length {
            f.late = Some(n);
            if r.end == u64::MAX {
                let frames = (f.stream.start as u64 + n).saturating_sub(r.first);
                let ms = (frames as u128 * 1000 / f.stream.rate as u128) as u32;
                length = Some(News::Length(ms, true));
            }
        }
        [moved, length].into_iter().flatten().for_each(|n| self.tell(n));
        STUDY
    }
    /// A card that was out for a moment, or lost its contact, has forgotten the files that were open: goes on in a new one
    /// where the old one broke off. When that does not work either, all stays as it was.
    fn reopen(&mut self) {
        let (Some(r), Some(f)) = (&mut self.reading, &mut self.file) else { return };
        if self.ring.room(0).is_none() {
            return;
        }
        let Ok(mut demux) = self.opener.open(&f.track) else { return };
        if *demux.stream() != *f.stream {
            return; // another card
        }
        let from = r.counted.max(r.from);
        if let Ok(at) = demux.seek(from) {
            f.demux = demux;
            f.study = true;
            (r.from, r.counted) = (from, at);
            self.ring.note(Kind::Run, self.turn, r.for_cook(from), r.for_cook(r.until));
        }
    }
    /// This run is read to its end.
    fn over(&mut self) -> Step {
        let (Some(r), Some(f)) = (&mut self.reading, &mut self.file) else { return Step::Did };
        // A piece without a sound would go round for ever. Once is enough to come back into it. And if the end of the song has
        // left less than a twentieth of a second of it, so many seams would never be enough sound to begin with.
        let least = f.stream.rate as u64 / 20;
        let long = |a: u64| r.counted.min(r.until) >= a + least;
        if let Some((a, b)) = r.piece.filter(|p| r.silent < 2 && long(p.0)) {
            if self.ring.room(0).is_none() {
                return SOON;
            }
            match f.demux.seek(a) {
                Ok(at) => {
                    (r.from, r.until, r.counted, r.silent) = (a, b, at, r.silent + 1);
                    self.ring.note(Kind::Run, self.turn, a, b);
                    return Step::Did;
                }
                Err(e) => {
                    if let Some(wait) = self.once_more(&e) {
                        return wait;
                    }
                    self.file = None;
                    self.tell(News::Breaks(e, 0));
                    return Step::Did;
                }
            }
        }
        did(self.finish(true))
    }
}
fn did(done: bool) -> Step {
    if done {
        Step::Did
    } else {
        SOON
    }
}
