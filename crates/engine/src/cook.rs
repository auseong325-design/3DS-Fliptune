// SPDX-License-Identifier: MIT
use crate::feeder::Start;
use crate::packed::{self, Kind, Rec};
use crate::shared::{Shared, HERE};
use crate::sound::{self, Spot, What};
use crate::{Decoder, Decoders, News, Wake};
use alloc::{boxed::Box, sync::Arc, vec::Vec};
use core::sync::atomic::Ordering::*;
use ft_base::sync::Tx;
use ft_base::{Error, Res, Step};
use ft_dsp::{loud::Meter, resample::Resampler, Frame, Rate};

/// Frames that go through the rate changer at once
const BLOCK: usize = 256;
/// The clock is corrected every so many frames
const CLOCK: u32 = 8192;
/// Where the wave breaks off (a lost packet, the seam of a repeated piece), the step is spread over so many frames.
const HEAL: u32 = 128;
/// So many packets in a row that cannot be decoded end the song: only a few when nothing of it was heard before, later more,
/// because a small damaged place is no reason to lose the rest. And so many without a sound
const BAD: [u32; 2] = [50, 1000];
const MUTE: u32 = 5000;
/// Somebody wakes this part when there is something to do; this is only in case that gets lost.
const LONG: Step = Step::Wait(5000);
/// Voice makes room for a mark at any moment.
const SOON: Step = Step::Wait(5);

/// The song at hand. Positions are decoded ones as the decoder counts them.
struct Song {
    s: Arc<Start>,
    gain: f32,
    /// The rate that the file claims, and the one that positions are counted in: the decoder's, once that is known
    claimed: u32,
    rate: u32,
    /// Where the song begins; where this run begins and ends, also as the file counts it
    first: u64,
    from: u64,
    until: u64,
    run: (u64, u64),
    /// Signed frames from the packet clock to the file clock, at the claimed rate.
    shift: i64,
    /// See `Stream::untimed`
    untimed: bool,
    /// What the next packet should begin with; `None` after a jump, when the packet has to say it
    pos: Option<u64>,
    /// Its first frame is in the ring
    begun: bool,
    /// Given up: nothing of what is still in the ring is used
    over: bool,
    bad: u32,
    /// Frames of these that were replaced by silence
    gone: u64,
    mute: u32,
    /// Frames of the last packet
    usual: u64,
    /// The present packet is longer than there is room for, and more of it is to come.
    more: bool,
    /// The decoder has given what it held back behind the last packet
    empty: bool,
}
/// How to take back the follower
struct Undo {
    turn: u32,
    spot: Spot,
    /// If the song before it was still inside of the rate changer: that song, and its rate. `Cook::before` is the changer as it
    /// was then.
    inside: Option<(u32, u32)>,
}
/// Turns packets into sound at the rate of the output.
pub struct Cook {
    sh: Arc<Shared>,
    wake: Arc<dyn Wake>,
    decoders: Box<dyn Decoders>,
    packed: packed::Rx,
    starts: [Option<Arc<Start>>; 2],
    sound: sound::Tx,
    /// So many frames Voice wants to see before it begins
    start: u32,
    news: Tx<(u32, News)>,

    dec: Option<Box<dyn Decoder>>,
    /// The file that `dec` belongs to
    file: u32,
    /// The start associated with the live predictor, independent of the
    /// feeder's two mutable start slots. Never holds a second decoder.
    history: Option<Arc<Start>>,
    song: Option<Song>,
    /// What the last packet became, and the part of it that still has to go on
    pcm: Vec<[i32; 2]>,
    /// The decoder works its way to the place of a jump
    far: bool,
    left: (usize, usize),
    /// Decoded position of the next frame to go on
    at: u64,
    /// Silence before that, in place of what is lost
    lost: u64,
    block: Box<[Frame; BLOCK]>,
    ready: (usize, usize),
    /// The last frame that went on; what is left of a step, and for how many frames
    last: Frame,
    step: Frame,
    heal: u32,
    /// `HEAL`; the tests that compare every frame switch it off
    pub(crate) healing: u32,
    /// The next frame does not continue the last one
    torn: bool,
    /// The place in the song jumps with the next frame
    moved: bool,

    res: Resampler,
    /// Always there: at the seam of two songs nothing may have to be asked for.
    before: Resampler,
    rate: u32,
    /// The song whose last frames are still in the rate changer: its follower may run on without a seam
    tail: Option<u32>,
    /// Those frames are being let out
    closing: bool,
    undo: Option<Undo>,
    since_mark: u32,
    /// Frames of the output since the start, goes round
    made: u32,
    /// The ring was full and is not yet half empty
    rests: bool,
    meter: Box<Meter>,
    /// The song at hand went through the meter from its first frame on
    measures: bool,
}
impl Cook {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        sh: Arc<Shared>,
        wake: Arc<dyn Wake>,
        decoders: Box<dyn Decoders>,
        packed: packed::Rx,
        sound: sound::Tx,
        start: u32,
        news: Tx<(u32, News)>,
        out: Rate,
    ) -> Self {
        let rate = 44_100;
        Cook {
            sh,
            wake,
            decoders,
            packed,
            starts: [None, None],
            sound,
            start,
            news,
            dec: None,
            file: 0,
            history: None,
            song: None,
            pcm: Vec::new(),
            far: false,
            left: (0, 0),
            at: 0,
            lost: 0,
            block: Box::new([[0.0; 2]; BLOCK]),
            ready: (0, 0),
            last: [0.0; 2],
            step: [0.0; 2],
            heal: 0,
            healing: HEAL,
            torn: false,
            moved: false,
            res: Resampler::new(Rate::hz(rate), out),
            before: Resampler::new(Rate::hz(rate), out),
            rate,
            tail: None,
            closing: false,
            undo: None,
            since_mark: 0,
            made: 0,
            rests: false,
            meter: Box::new(Meter::new(out)),
            measures: false,
        }
    }
    /// Decodes at most one packet, or changes the rate of what is there.
    pub fn step(&mut self) -> Step {
        let s = self.work();
        if self.packed.airy() && Shared::noted(&self.sh.feeder_rests) {
            self.wake.feeder();
        }
        s
    }
    /// How urgent: 0 there is plenty, 255 the sound is about to run dry. The console raises the thread with it.
    pub fn hurry(&self) -> u8 {
        if self.far {
            return 0; // seconds of work: the screens go before it
        }
        self.sh.hurry(self.sound.fill(), self.sound.cap())
    }
    /// Frames of the output that it has made since the start, a number that goes round: what its work is measured by.
    pub fn made(&self) -> u32 {
        self.made
    }

    fn work(&mut self) -> Step {
        self.forget_the_dead();
        if self.ready.0 < self.ready.1 || self.lost > 0 || self.left.0 < self.left.1 {
            return self.rest().unwrap_or_else(|| self.pour());
        }
        let Some(rec) = self.record() else { return self.idle() };
        match rec.kind {
            Kind::Start => self.start(&rec),
            Kind::Run => self.run(&rec),
            Kind::Shift => {
                if let Some(s) = &mut self.song {
                    s.shift = rec.at as i64;
                    s.run.1 = rec.until;
                    s.until = s.scaled(rec.until);
                }
            }
            Kind::Packet => {
                if let Some(wait) = self.rest() {
                    return wait;
                }
                if !self.decode(&rec) {
                    return Step::Did; // on its way to this packet
                }
                if self.song.as_ref().is_some_and(|s| s.more && !s.over) {
                    return Step::Did; // the same packet again
                }
            }
            Kind::End => {
                if rec.at > 0 && self.song.as_ref().is_some_and(|s| !s.empty && !s.over) {
                    if let Some(wait) = self.rest() {
                        return wait;
                    }
                    self.decode(&rec);
                    return Step::Did;
                }
                if !self.end(rec.at > 0) {
                    return SOON;
                }
            }
            Kind::Wrap => {}
        }
        self.packed.next(&rec);
        Step::Did
    }
    /// Throws away what a new wish has made worthless.
    fn forget_the_dead(&mut self) {
        if let Some(u) = self.undo.take_if(|u| self.sh.dead(u.turn)) {
            // After a jump the end of the song before is as worthless as this.
            let jump = self.sh.wish().0 >= u.turn;
            if !jump {
                self.sound.back(u.spot);
                self.closing = false;
                self.tail = None;
                if let Some((tail, rate)) = u.inside {
                    core::mem::swap(&mut self.res, &mut self.before);
                    (self.tail, self.rate) = (Some(tail), rate);
                }
            }
            self.sh.void.store(u.turn, Release); // Voice did not and will not pass that gate by itself
            if jump {
                self.wake.voice(); // it waits before the gate, perhaps asleep, and all behind it only takes room
            }
        }
        if self.song.as_ref().is_some_and(|s| self.sh.dead(s.s.turn)) {
            self.drop_song();
        }
        if self.tail.is_some_and(|t| self.sh.dead(t)) {
            self.tail = None;
            self.closing = false;
        }
    }
    fn drop_song(&mut self) {
        self.song = None;
        self.left = (0, 0);
        self.ready = (0, 0);
        self.lost = 0;
        self.far = false;
        self.sh.way.store(HERE, Relaxed);
    }
    /// The next record that still means something. Steps over the others.
    fn record(&mut self) -> Option<Rec> {
        loop {
            let rec = self.packed.peek()?;
            let mine = self.song.as_ref().is_some_and(|s| s.s.turn == rec.turn && (!s.over || rec.kind == Kind::End));
            if mine || rec.kind == Kind::Start && !self.sh.dead(rec.turn) {
                return Some(rec);
            }
            self.packed.next(&rec);
        }
    }
    /// The ring was full: sleeps until half of it was heard.
    fn rest(&mut self) -> Option<Step> {
        let half = self.sound.cap() / 2;
        self.rests &= self.sound.fill() > half;
        self.rests.then(|| self.sleep_until(half))
    }
    /// Voice wakes this part when no more than `left` frames are there.
    fn sleep_until(&mut self, left: u32) -> Step {
        self.sh.note(|s| s.cook_below.store(left, Relaxed));
        if self.sound.fill() > left {
            LONG
        } else {
            Step::Did
        }
    }
    /// Nothing to decode at the moment.
    fn idle(&mut self) -> Step {
        if self.song.is_none() && self.sh.stopped.load(Acquire) {
            self.history = None;
            self.dec = None;
        }
        if self.tail.is_some() {
            // Nobody follows yet. The last frames stay inside until they are needed, so that he may still come.
            let enough = self.start.max(self.sound.cap() / 4);
            if self.sound.fill() > enough {
                return self.sleep_until(enough);
            }
            return if self.close() { Step::Did } else { SOON };
        }
        self.sh.note(|s| s.cook_idle.store(true, Relaxed));
        if self.packed.peek().is_some() {
            Step::Did
        } else {
            LONG
        }
    }
    fn start(&mut self, rec: &Rec) {
        if let Some(s) = self.sh.starts.take() {
            self.starts = *s;
        }
        let Some(s) = self.starts.iter().flatten().find(|s| s.turn == rec.turn).cloned() else { return };
        self.sh.decoding.store(rec.turn, Relaxed);
        let made = match &s.stream {
            Some(stream) => self.make(stream, &s),
            None => {
                // A failed jump has no stream. Free the previous decoder and never report
                // its length as the length of the missing file.
                self.history = None;
                self.dec = None;
                Ok(())
            }
        };
        let rate = s.stream.as_ref().map_or(1, |s| s.rate);
        let song = Song {
            gain: if s.gain > 0.0 && s.gain < 64.0 { s.gain } else { 1.0 },
            claimed: rate,
            rate,
            first: s.first,
            from: 0,
            until: 0,
            run: (0, 0),
            shift: 0,
            untimed: s.stream.as_ref().is_some_and(|s| s.untimed()),
            pos: None,
            begun: false,
            over: s.stream.is_none(),
            bad: 0,
            gone: 0,
            mute: 0,
            usual: 0,
            more: false,
            empty: false,
            s,
        };
        self.song = Some(song);
        if let Err(e) = made {
            return self.give_up(News::Hopeless(e));
        }
        let Some(n) = self.dec.as_ref().and_then(|d| d.frames()) else { return };
        self.sh.length.store(n.min(u32::MAX as u64) as u32, Relaxed);
        self.sh.sized.store(rec.turn, Release);
        self.wake.feeder();
        self.tell(rec.turn, News::Length((n as u128 * 1000 / rate as u128) as u32, true));
    }
    fn make(&mut self, s: &ft_media::Stream, start: &Arc<Start>) -> Res<()> {
        if self.file != start.file || self.dec.is_none() {
            // A small MP4 fits entirely in the compressed ring. Feeder can
            // already be reading its successor while this decoder is still
            // working through the song. On a jump, match both the full path
            // and configuration. USAC rechecks every skipped input packet
            // before emitting output. Other codecs always open a fresh decoder.
            let resume = start.jump
                && self
                    .history
                    .as_ref()
                    .is_some_and(|old| old.history_path == start.history_path && old.stream.as_deref() == Some(s));
            if !resume || self.dec.is_none() {
                self.history = None;
                self.dec = None;
                self.dec = Some(self.decoders.make(s)?);
            }
            self.history = start.history_path.as_ref().map(|_| start.clone());
            self.file = start.file;
        }
        let piece = self.dec.as_ref().and_then(|d| d.piece());
        let want = piece.unwrap_or(s.packet_frames) as usize;
        if self.pcm.len() < want {
            self.pcm = Vec::new(); // first gives back what it has
            self.pcm.try_reserve_exact(want).map_err(|_| Error::NoMemory)?;
            self.pcm.resize(want, [0; 2]);
        }
        Ok(())
    }
    fn tell(&mut self, turn: u32, n: News) {
        let _ = self.news.put((turn, n)); // see `Feeder::tell`
        self.wake.main();
    }
    /// The present song is not worth going on with.
    fn give_up(&mut self, n: News) {
        let Some(s) = &mut self.song else { return };
        s.over = true;
        let turn = s.s.turn;
        self.sh.enough.store(turn, Release);
        self.wake.feeder();
        self.tell(turn, n);
    }
    fn run(&mut self, rec: &Rec) {
        let mut end = u64::MAX;
        if let Some(d) = &mut self.dec {
            d.restart(rec.at);
            end = d.frames().unwrap_or(end);
        }
        let Some(s) = &mut self.song else { return };
        self.measures = false; // `begin` says yes, a piece of the song that comes again is not the song
        (s.more, s.empty) = (false, false);
        s.run = (rec.at, rec.until);
        (s.from, s.until) = (s.scaled(rec.at), s.scaled(rec.until).min(end));
        s.pos = None;
        self.torn = true;
    }
    /// False: the decoder is not there yet.
    fn decode(&mut self, rec: &Rec) -> bool {
        let (Some(s), Some(d)) = (&mut self.song, &mut self.dec) else { return true };
        let end = rec.kind == Kind::End;
        let rest = s.more || end;
        let data = self.packed.data(rec);
        let ready = if rest { Ok(true) } else { d.ready(data) };
        self.far = ready == Ok(false);
        let progress = if self.far {
            s.ms(d.reached()).min(HERE - 1)
        } else if rec.warm_up && s.s.stream.as_ref().is_some_and(|t| t.codec == ft_media::Codec::Usac) {
            // A cold seek may have to rebuild a long prediction history.
            s.ms(rec.at).min(HERE - 1)
        } else {
            HERE
        };
        self.sh.way.store(progress, Relaxed);
        let got = match ready {
            Ok(false) => return false,
            Ok(true) if end => d.end(&mut self.pcm).or(Ok(0)),
            Ok(true) if s.more => d.more(&mut self.pcm),
            Ok(true) => d.decode(data, &mut self.pcm),
            Err(e) => Err(e),
        };
        // Do not re-run a cancelled program, or conceal a failed lossless
        // extension / prediction frame with silence, even during preroll.
        if let Err(why) = got {
            if s.s.stream.as_ref().is_some_and(|stream| {
                stream.new_only()
                    || matches!(stream.codec, ft_media::Codec::Lc3 | ft_media::Codec::Xll)
                    || stream.codec == ft_media::Codec::WavPack && stream.extra.as_slice() == b"WVC"
            }) {
                let news = if s.begun { News::Breaks(why, s.ms(rec.at)) } else { News::Hopeless(why) };
                self.history = None;
                self.dec = None;
                self.give_up(news);
                return true;
            }
        }
        let got = got.map(|n| n.min(self.pcm.len()) as u64);
        s.more = !end && d.piece().is_some() && got.as_ref().is_ok_and(|&n| n > 0);
        if rest && got == Ok(0) {
            s.empty = end;
            return true;
        }
        let rate = d.rate().max(1);
        if let Some(end) = d.frames().filter(|&n| n < s.until) {
            // It was silent for so long that it is over. What Feeder has named behind it makes no sound.
            s.until = end;
            let _ = self.news.put((s.s.turn, News::Length(s.ms(end), true)));
        }
        if got.is_ok() && !s.begun {
            s.scale_to(rate);
        }
        if rec.warm_up {
            return true;
        }
        // A broken packet is as long as the file says, or as the last good one
        let (missing, n) = match got {
            Ok(n) => (0, n),
            Err(_) if rec.frames == 0 => (s.usual, 0),
            Err(_) => (s.scaled(rec.frames as u64), 0),
        };
        s.bad = if got.is_ok() { 0 } else { s.bad + 1 };
        s.usual = n.max(missing);
        // From `pos` to `begin` something is missing, from there on is what was decoded
        let at = s.scaled(rec.at);
        let (at, missing) = match s.pos {
            Some(p) if rest => (p, missing.saturating_sub(p.saturating_sub(at))),
            // A file that does not know its frames has only rough times in it, and the decoder may be a packet behind.
            Some(p) if rec.frames == 0 && (s.untimed || at.abs_diff(p) < rate as u64 / 2) => (p, missing),
            _ => (at, missing),
        };
        let pos = s.pos.unwrap_or(at);
        // A file may put its numbers right, backwards (see `Demux::seek`). Half a packet is no mere rounding.
        let pos = if pos > at + s.usual / 2 { at } else { pos };
        let begin = at.max(pos) + missing;
        s.pos = Some(begin + n);
        let part = |p: u64| s.until.min(p).saturating_sub(begin).min(n) as usize;
        self.left = (s.from.saturating_sub(begin).min(n) as usize, part(begin + n));
        self.lost = 0;
        if s.begun {
            // never very long, whatever the file says, nor when many small packets in a row are broken
            let lost = begin.min(s.until).saturating_sub(pos.max(s.from));
            self.lost = lost.min((rate as u64).saturating_sub(s.gone));
        }
        s.gone = if missing > 0 { s.gone + self.lost } else { 0 };
        let first = begin + self.left.0 as u64 - self.lost;
        self.moved |= self.at != first;
        self.torn |= self.lost > 0;
        self.at = first;
        let mute = self.lost == 0 && self.left.0 >= self.left.1;
        s.mute = if mute { s.mute + 1 } else { 0 };
        let broken = s.bad >= BAD[s.begun as usize];
        if broken || s.mute >= MUTE {
            let why = Error::Bad(if broken { "nothing but broken packets" } else { "packets without sound" });
            let ms = s.ms(pos);
            let begun = s.begun;
            (self.lost, self.left) = (0, (0, 0));
            self.give_up(if begun { News::Breaks(why, ms) } else { News::Hopeless(why) });
        } else if s.begun && s.bad > 0 && s.bad.is_multiple_of(BAD[0]) {
            // Garbage can leave a decoder in a state that no good packet gets it out of.
            let (stream, ms) = (s.s.stream.clone(), s.ms(pos));
            self.dec = None;
            match stream.map(|s| self.decoders.make(&s)) {
                Some(Ok(d)) => self.dec = Some(d),
                Some(Err(e)) => self.give_up(News::Breaks(e, ms)),
                None => {}
            }
        }
        true
    }
    /// Changes the rate of what is there and puts it into the ring.
    fn pour(&mut self) -> Step {
        let rate = self.dec.as_ref().map_or(self.rate, |d| d.rate().max(1));
        match &mut self.song {
            None => {
                self.drop_song();
                return Step::Did;
            }
            Some(s) if !s.begun => {
                if !self.begin(rate) {
                    return SOON;
                }
            }
            // files glued together do this
            Some(_) if rate != self.rate => {
                if !self.let_out() {
                    return SOON;
                }
                self.tune(rate);
            }
            _ => {}
        }
        loop {
            if self.ready.0 == self.ready.1 && !self.refill() {
                return Step::Did;
            }
            if self.moved {
                self.moved = false;
                self.clock(self.ready.1 as u64, self.ahead());
            }
            let space = self.sound.space();
            if space.is_empty() {
                self.rests = true;
                return self.rest().unwrap_or(Step::Did);
            }
            let (taken, put) = self.res.run(&self.block[self.ready.0..self.ready.1], space);
            if self.measures {
                self.meter.run(&space[..put]);
            }
            self.sound.put(put);
            self.ready.0 += taken;
            self.since_mark += put as u32;
            self.made = self.made.wrapping_add(put as u32);
            if self.since_mark >= CLOCK && self.sound.in_order() {
                self.clock((self.ready.1 - self.ready.0) as u64 + self.res.inside() as u64, 0);
            }
        }
    }
    /// Tells Voice the place of the frame that lies `back` frames of the song before the next one to be fetched.
    fn clock(&mut self, back: u64, ahead: u32) {
        let Some(s) = &self.song else { return };
        // these marks may be left out, the others need the room
        if self.sound.marks_free() > 8 {
            let at = self.at.saturating_sub(back + s.first);
            self.sound.mark(What::Here, s.s.turn, ahead, us(at, s.rate));
            self.since_mark = 0;
        }
    }
    /// Frames of the output that belong to what is inside of the rate changer
    fn ahead(&self) -> u32 {
        (self.res.inside() * self.res.ratio() as f32 + 0.5) as u32
    }
    /// Fetches the next frames: silence for what is lost, then the packet.
    fn refill(&mut self) -> bool {
        let quiet = self.lost > 0;
        let n = if quiet {
            let n = self.lost.min(BLOCK as u64) as usize;
            self.block[..n].fill([0.0; 2]);
            self.lost -= n as u64;
            n
        } else {
            let Some(s) = &self.song else { return false };
            let n = (self.left.1.saturating_sub(self.left.0)).min(BLOCK);
            if n == 0 {
                return false;
            }
            let k = s.gain * (1.0 / 2_147_483_648.0);
            for (b, p) in self.block.iter_mut().zip(&self.pcm[self.left.0..self.left.0 + n]) {
                *b = [p[0] as f32 * k, p[1] as f32 * k];
            }
            self.left.0 += n;
            n
        };
        self.at += n as u64;
        self.ready = (0, n);
        if self.torn {
            self.step = [self.last[0] - self.block[0][0], self.last[1] - self.block[0][1]];
            self.heal = self.healing;
        }
        for f in &mut self.block[..n.min(self.heal as usize)] {
            let k = self.heal as f32 * (1.0 / HEAL as f32);
            *f = [f[0] + self.step[0] * k * k, f[1] + self.step[1] * k * k];
            self.heal -= 1;
        }
        self.last = self.block[n - 1];
        self.torn = quiet && self.lost == 0;
        true
    }
    /// The first frames of the song are there: marks its beginning, joined to the song before where that is possible.
    /// False: no room yet.
    fn begin(&mut self, rate: u32) -> bool {
        let Some(s) = &self.song else { return true };
        let (turn, jump) = (s.s.turn, s.s.jump);
        let us = us(self.at.saturating_sub(s.first), s.rate);
        if jump {
            self.tail = None;
            self.closing = false;
        } else if (self.closing || !self.sound.in_order()) && !self.close() {
            return false;
        }
        let room = self.sound.cap() - self.sound.fill();
        if self.sound.marks_free() < 4 || !jump && room < self.ahead() + 2 {
            return false;
        }
        if jump {
            self.tune(rate);
            self.sound.mark(What::Start { clean: us == 0 }, turn, 0, us);
        } else {
            // The gate stands before the last frames of the song before: they are the first that can depend on this one.
            self.sound.mark(What::Gate, turn, 0, 0);
            let spot = self.sound.spot();
            let inside = self.tail.take().map(|t| (t, self.rate));
            if inside.is_some() {
                self.before.copy(&self.res);
            }
            if rate != self.rate {
                self.let_out(); // into the room that was asked for
            }
            if rate != self.rate || inside.is_none() {
                self.tune(rate);
            }
            self.sound.mark(What::Begin, turn, self.ahead(), us);
            self.undo = Some(Undo { turn, spot, inside });
        }
        if let Some(s) = &mut self.song {
            s.begun = true;
            self.measures = s.s.measure && us == 0;
            self.meter.reset();
        }
        (self.torn, self.moved, self.heal, self.since_mark) = (false, false, 0, 0);
        true
    }
    /// The rate changer begins with silence.
    fn tune(&mut self, rate: u32) {
        self.res.set(Rate::hz(rate));
        self.res.reset();
        self.rate = rate;
    }
    /// Empties the rate changer into the ring. False: no room yet.
    fn let_out(&mut self) -> bool {
        loop {
            let space = self.sound.space();
            if space.is_empty() {
                return false;
            }
            match self.res.flush(space) {
                0 => return true,
                n => self.sound.put(n),
            }
        }
    }
    /// The end of the song before: lets out its last frames and marks the place. False: no room yet.
    fn close(&mut self) -> bool {
        let Some(turn) = self.tail else { return true };
        self.closing = true;
        if self.sound.marks_free() == 0 || !self.let_out() {
            return false;
        }
        self.sound.mark(What::Over, turn, 0, 0);
        self.sh.over.store(turn, Release);
        self.tail = None;
        self.closing = false;
        true
    }
    /// All packets of the song were used; `whole`: up to the end of the file. False: no room yet.
    fn end(&mut self, whole: bool) -> bool {
        let Some(s) = &self.song else { return true };
        let (turn, begun) = (s.s.turn, s.begun);
        // Of a follower that cannot be played nobody ever hears; Control takes it back.
        if begun || s.s.jump || !s.over {
            // even a song without a single frame begins and ends
            if !begun && !self.begin(self.rate) {
                return false;
            }
            if let Some((s, pos)) = self.song.as_ref().filter(|s| whole && !s.over).and_then(|s| Some((s, s.pos?))) {
                self.tell(turn, News::Length(s.ms(pos.min(s.until)), true));
            }
            if let Some(s) = self.song.as_ref().filter(|s| self.measures && !s.over) {
                self.tell(turn, News::Loud(self.meter.result().without(s.gain)));
            }
            self.tail = Some(turn);
        }
        self.song = None;
        true
    }
}
impl Song {
    fn ms(&self, pos: u64) -> u32 {
        let shift = self.scaled(self.shift.unsigned_abs());
        let pos = if self.shift < 0 { pos.saturating_sub(shift) } else { pos.saturating_add(shift) };
        (us(pos.saturating_sub(self.first), self.rate) / 1000) as u32
    }
    /// The decoder has shown its true rate: positions are counted in its frames from now on. Before the song has begun.
    fn scale_to(&mut self, rate: u32) {
        if self.rate != rate {
            (self.rate, self.pos) = (rate, None);
            self.first = self.scaled(self.s.first);
            (self.from, self.until) = (self.scaled(self.run.0), self.scaled(self.run.1));
        }
    }
    /// A position of the file for a decoder that counts faster (HE-AAC that only the decoder has recognized)
    fn scaled(&self, p: u64) -> u64 {
        if p == u64::MAX || self.rate == self.claimed {
            p
        } else {
            (p as u128 * self.rate as u128 / self.claimed as u128) as u64
        }
    }
}
fn us(frames: u64, rate: u32) -> u64 {
    (frames as u128 * 1_000_000 / rate.max(1) as u128) as u64
}
