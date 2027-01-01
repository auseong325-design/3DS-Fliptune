// SPDX-License-Identifier: MIT
use crate::mixer::{self, Numbered};
use crate::shared::{Mode, Plan, Shared, Wanted, HERE};
use crate::speech::{self, Speech};
use crate::{packed, sound, Bank, Cue, Event, News, Now, State, Track, Wake};
use alloc::{boxed::Box, collections::VecDeque, sync::Arc};
use core::sync::atomic::Ordering::*;
use ft_base::sync::{Rx, Tx};
use ft_base::Error;
use ft_dsp::{eq::BANDS, guise, Frame, Rate};

struct Song {
    /// 0: has no number at the moment, so nobody else knows it
    turn: u32,
    track: Track,
    /// Its length, and whether that is certain
    len_ms: Option<(u32, bool)>,
    work: Option<u8>,
    resident: bool,
    audio: crate::AudioPath,
    /// `Began` went out, or never will because it failed
    told: bool,
    /// Where it breaks off, to be told when the ear gets there
    breaks: Option<(Error, u32)>,
    /// To be added to its place, see `News::Moved`
    moved: i32,
}
impl Song {
    fn new(track: Track) -> Self {
        Song {
            turn: 0,
            track,
            len_ms: None,
            work: None,
            resident: false,
            audio: crate::AudioPath::Usual,
            told: false,
            breaks: None,
            moved: 0,
        }
    }
    fn is(&self, t: &Track) -> bool {
        let s = &self.track;
        s.id == t.id && s.path == t.path && s.part == t.part && s.gain == t.gain
    }
}
/// The remote control. Every call returns at once; the sound follows within a few milliseconds.
pub struct Control {
    sh: Arc<Shared>,
    wake: Arc<dyn Wake>,
    news: [Rx<(u32, News)>; 2],
    packed: packed::Gauge,
    sound: sound::Gauge,
    out: Rate,
    cues: Tx<mixer::Request>,
    old_banks: Rx<Numbered>,
    banks: u32,
    old_speech: Rx<speech::Order>,
    speeches: u32,
    /// Where the last one begins
    speech_from: u32,

    /// The last number given away
    turns: u32,
    mode: Mode,
    now: Option<Song>,
    next: Option<Song>,
    /// The song before, as long as the ear is still in it
    before: Option<Song>,
    piece: Option<(u32, u32)>,
    /// The wanted turn, and the turn of the last jump and where it went
    turn: u32,
    jumped: u32,
    from_ms: u32,
    events: VecDeque<Event>,
}
impl Control {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        sh: Arc<Shared>,
        wake: Arc<dyn Wake>,
        news: [Rx<(u32, News)>; 2],
        packed: packed::Gauge,
        sound: sound::Gauge,
        out: Rate,
        cues: Tx<mixer::Request>,
        old_banks: Rx<Numbered>,
        old_speech: Rx<speech::Order>,
    ) -> Self {
        Control {
            sh,
            wake,
            news,
            packed,
            sound,
            out,
            cues,
            old_banks,
            banks: 0,
            old_speech,
            speeches: 0,
            speech_from: 0,
            turns: 0,
            mode: Mode::Pause,
            now: None,
            next: None,
            before: None,
            piece: None,
            turn: 0,
            jumped: 0,
            from_ms: 0,
            events: VecDeque::new(),
        }
    }
    /// Fades out what is heard (about 12 ms) and starts this song, at `from_ms`. `run` false: loads it and stays paused there.
    /// Nothing follows until `follow` names it. Events about earlier songs that were not taken yet are dropped.
    pub fn play(&mut self, t: Track, from_ms: u32, run: bool) {
        self.settle();
        self.mode = if run { Mode::Run } else { self.quiet() };
        self.begin(Some(Song::new(t)), from_ms);
    }
    /// What follows when the song is over, without any gap. May be changed or taken back until the moment it is heard.
    /// Used up when it begins (`Event::Began`): then name the next one, also if it is the same song again.
    pub fn follow(&mut self, t: Option<Track>) {
        self.sync();
        if self.now.is_none() || self.next.is_none() && t.is_none() {
            return;
        }
        if self.next.as_ref().zip(t.as_ref()).is_some_and(|(s, t)| s.is(t)) {
            return; // what was read of it is still good
        }
        let old = self.next.as_ref().map_or(0, |s| s.turn);
        let mut new = t.map(Song::new);
        let turn = new.as_mut().map_or(0, |s| self.number(s));
        if !self.sh.rename(old, turn) {
            self.pass(); // the old one has begun this very moment
            self.sh.name(turn);
        }
        self.next = new;
        self.post();
        self.wake.voice(); // the song before may be over already
    }
    pub fn pause(&mut self) {
        self.halt(self.quiet());
    }
    /// Silence at once, without a fade: the headphones came out.
    pub fn cut(&mut self) {
        self.halt(Mode::Cut);
    }
    pub fn resume(&mut self) {
        self.halt(Mode::Run);
        self.wake.voice();
    }
    pub fn seek(&mut self, ms: u32) {
        self.settle();
        if self.now.is_some() {
            self.jump(ms);
        }
    }
    pub fn stop(&mut self) {
        self.settle();
        self.mode = self.quiet();
        self.begin(None, 0);
    }
    /// Repeats a piece of the song, seamlessly. The sound goes on where it is, or from the beginning of the piece if it
    /// is not inside. The next `play` forgets it. It is for the song that `Event::Began` told last: if the follower has
    /// begun this very moment, that one does not get a piece nobody chose in it.
    pub fn ab(&mut self, piece: Option<(u32, u32)>) {
        self.sync();
        let piece = piece.filter(|p| p.1 > p.0);
        let Some(s) = self.now.as_ref().filter(|_| piece != self.piece) else { return };
        let fresh = |e: &Event| matches!(e, Event::Began { id } if *id == s.track.id);
        if self.before.is_some() && (!s.told || self.events.iter().any(fresh)) {
            return;
        }
        let turn = self.turn;
        self.settle();
        if self.turn != turn {
            return;
        }
        let at = self.now().ms;
        self.piece = piece;
        self.jump(match piece {
            Some((a, b)) if at < a || at >= b => a,
            _ => at,
        });
    }
    /// 0 to 1, slides there
    pub fn volume(&mut self, v: f32) {
        self.fade(v, 30);
    }
    /// The same, taking its time
    pub fn fade(&mut self, v: f32, ms: u32) {
        self.sh.tone.set_volume(if v > 0.0 { v.min(1.0) } else { 0.0 }, ms, false);
    }
    /// Out of silence to full loudness. To be told before the song that begins with it.
    pub fn rise(&mut self, ms: u32) {
        self.sh.tone.set_volume(1.0, ms, true);
    }
    pub fn eq(&mut self, db: [f32; BANDS]) {
        self.sh.tone.set_eq(&db);
    }
    /// The song as a small radio or a cassette would play it
    pub fn guise(&mut self, kind: guise::Kind) {
        self.sh.tone.set_guise(kind);
    }
    /// The effects that can be played over the music. The old ones fall silent.
    pub fn bank(&mut self, b: Arc<Bank>) {
        self.banks += 1;
        self.sh.bank.post(Box::new((self.banks, b)));
        while self.old_banks.take().is_some() {}
    }
    /// Its loudness is its own, the volume of the music does not touch it.
    pub fn cue(&mut self, c: Cue) {
        self.send_cue(c, None);
    }
    /// Start both channels on the same sample, even at a mix block boundary.
    pub fn stereo(&mut self, left: Cue, right: u16) {
        self.send_cue(left, Some(right));
    }
    fn send_cue(&mut self, c: Cue, right: Option<u16>) {
        // A full queue drops the whole pair together.
        let _ = self.cues.put((self.banks, c, right));
        self.wake.voice();
    }
    /// Something of its own beside the music, in place of what was said until now. `None`: silence
    pub fn say(&mut self, s: Option<Speech>) {
        if s.is_none() && self.said().is_none() {
            return;
        }
        self.speeches += 1;
        self.speech_from = s.as_ref().map_or(0, |s| s.from_ms.min(s.len_ms()));
        self.sh.speech.post(Box::new((self.speeches, s)));
        while self.old_speech.take().is_some() {}
        self.wake.voice();
    }
    /// One more piece of the current recording, played at its own rate. A change of speech cancels it.
    pub fn say_more(&self, rate: u32, samples: Arc<dyn AsRef<[i16]> + Send + Sync>) {
        if self.said().is_some() {
            self.sh.more.post(Box::new((
                self.speeches,
                Some(Speech { samples, rate, from_ms: 0, speed: 1., gain: 1., music: 0., fade_ms: 200 }),
            )));
        }
    }
    /// The place in it that is heard, in its own milliseconds. `None`: it is over
    pub fn said(&self) -> Option<u32> {
        let s = &self.sh.said;
        let there = s.now.load(Acquire) == self.speeches;
        let at = if there { s.at_ms.load(Relaxed) } else { self.speech_from };
        (s.over.load(Acquire) < self.speeches).then_some(at)
    }
    /// What `cue` has begun goes out within so many seconds; the music goes on, and so does what is begun after this.
    pub fn hush(&mut self, seconds: f32) {
        self.cue(mixer::hush(seconds));
    }
    pub fn poll(&mut self) -> Option<Event> {
        while self.old_banks.take().is_some() {}
        while self.old_speech.take().is_some() {}
        self.sync();
        if let Some(e) = self.events.pop_front() {
            return Some(e);
        }
        let ms = self.sh.dry.swap(0, Relaxed);
        if ms > 0 {
            return Some(Event::Dry { ms });
        }
        let h = self.sh.ear.read();
        let s = self.now.as_mut().filter(|s| s.turn == h.turn && s.told && h.ended)?;
        if self.next.is_some() {
            return None;
        }
        if let Some((why, at_ms)) = s.breaks.take() {
            return Some(Event::Failed { id: s.track.id, why, at_ms });
        }
        let id = s.track.id;
        self.before = self.now.take();
        Some(Event::Finished { id })
    }
    /// Session listening clock. Source timestamps, seeking and mixer effects never advance it.
    /// The frame counter wraps after more than a day at the console rate.
    pub fn music_ms(&self) -> u32 {
        self.out.ms(self.sh.music_frames.load(Relaxed) as u64) as u32
    }
    pub fn now(&self) -> Now {
        let h = self.sh.ear.read();
        let on = |s: &Song, state, ms: u32, safe_ms| Now {
            state,
            id: s.track.id,
            ms: ms.saturating_add_signed(s.moved),
            len_ms: s.len_ms.map_or(0, |l| l.0),
            safe_ms,
            way: Some(self.sh.way.load(Relaxed)).filter(|&w| w != HERE && state == State::Loading),
            opened: Some(self.sh.opened.load(Relaxed))
                .filter(|&p| p != HERE && state == State::Loading)
                .map(|p| p as u8),
            work: s.work,
            resident: s.resident,
            audio: s.audio,
        };
        let paused = matches!(self.mode, Mode::Pause | Mode::Cut);
        let Some(s) = &self.now else {
            return self.before.as_ref().map_or(Now::default(), |s| on(s, State::Empty, h.ms, 0));
        };
        if h.turn < self.jumped {
            return on(s, if paused { State::Paused } else { State::Loading }, self.from_ms, 0);
        }
        let heard = [&self.before, &self.next].into_iter().flatten().find(|s| s.turn == h.turn).unwrap_or(s);
        let state = match () {
            _ if paused => State::Paused,
            _ if h.ended && self.next.is_none() => State::Empty,
            _ if h.ended || h.dry => State::Loading,
            _ => State::Playing,
        };
        on(heard, state, h.ms, self.out.ms(self.sound.fill() as u64) as u32 + self.packed.ms())
    }
    /// The newest sound that was heard, music only, before the volume. Returns how much was written: at most 1,024 frames,
    /// 0 when nothing sounds.
    pub fn heard(&self, out: &mut [Frame]) -> usize {
        self.sh.tap.read(out)
    }

    /// The song that the last wish was about
    #[cfg(test)]
    pub(crate) fn present(&self) -> Option<u32> {
        self.now.as_ref().map(|s| s.track.id)
    }
    #[cfg(test)]
    pub(crate) fn piece(&self) -> Option<(u32, u32)> {
        self.piece
    }
    /// Brings what is known here up to date: what Feeder and Cook have found out, and whether the follower has begun.
    fn sync(&mut self) {
        for i in 0..self.news.len() {
            while let Some((turn, n)) = self.news[i].take() {
                self.learn(turn, n);
            }
        }
        if self.sh.claimed() {
            self.pass();
            self.post();
        }
        let heard = self.sh.ear.read().turn;
        if let Some(s) = self.now.as_mut().filter(|s| s.turn == heard && !s.told) {
            s.told = true;
            self.events.push_back(Event::Began { id: s.track.id });
        }
    }
    fn learn(&mut self, turn: u32, n: News) {
        let present = self.turn == turn;
        let Some(s) = (if present { &mut self.now } else { &mut self.next }).as_mut().filter(|s| s.turn == turn) else {
            return; // nobody wants to hear about it any more
        };
        let id = s.track.id;
        match n {
            // after a jump comes the first guess again
            News::Length(_, false) if s.len_ms.is_some() => {}
            News::Length(ms, sure) => {
                if s.len_ms.replace((ms, sure)).is_some_and(|old| old.0 != ms) && present {
                    self.events.push_back(Event::Length { id, ms });
                }
            }
            News::Work(share, resident, audio) => (s.work, s.resident, s.audio) = (share, resident, audio),
            News::Moved(ms) => s.moved = ms,
            News::Breaks(why, at_ms) => s.breaks = Some((why, at_ms)),
            News::Loud(is) => self.events.push_back(Event::Loud { id, is }),
            News::Hopeless(why) => {
                s.told = true;
                self.events.push_back(Event::Failed { id, why, at_ms: 0 });
                if !present {
                    self.sh.rename(turn, 0); // it has no sound, so it cannot have begun
                    self.next = None;
                }
            }
        }
    }
    /// The follower has begun: it is the present song now, and nothing follows it yet.
    fn pass(&mut self) {
        let Some(next) = self.next.take() else { return };
        self.turn = next.turn;
        self.piece = None;
        self.sh.want(self.turn, self.mode); // before another follower is named
        self.sh.name(0);
        if let Some(mut s) = self.now.replace(next) {
            let id = s.track.id;
            if !s.told {
                self.events.push_back(Event::Began { id });
            }
            if let Some((why, at_ms)) = s.breaks.take() {
                self.events.push_back(Event::Failed { id, why, at_ms });
            }
            self.before = Some(s);
        }
    }
    fn number(&mut self, s: &mut Song) -> u32 {
        self.turns += 1;
        (s.turn, s.moved) = (self.turns, 0);
        self.turns
    }
    /// Takes the number of the follower away, so that nothing begins while a wish is put together.
    fn settle(&mut self) {
        self.sync();
        let Some(s) = &mut self.next else { return };
        if self.sh.rename(s.turn, 0) {
            s.turn = 0;
        } else {
            self.pass(); // it has begun this very moment
        }
    }
    /// Another song, or none
    fn begin(&mut self, s: Option<Song>, from_ms: u32) {
        self.events.clear();
        self.sh.dry.store(0, Relaxed);
        self.piece = None;
        self.before = None;
        self.next = None;
        self.now = s;
        self.jump(from_ms);
    }
    /// Gives the present song and its follower new numbers. Everything that is on its way becomes void. After `settle`.
    fn jump(&mut self, from_ms: u32) {
        self.turns += 1;
        self.turn = self.turns;
        self.jumped = self.turn;
        self.from_ms = from_ms;
        if let Some(s) = &mut self.now {
            s.turn = self.turn;
            s.breaks = None;
        }
        self.sh.want(self.turn, self.mode);
        if let Some(mut s) = self.next.take() {
            let turn = self.number(&mut s);
            self.sh.name(turn);
            self.next = Some(s);
        }
        self.post();
        self.wake.voice();
    }
    fn post(&mut self) {
        let now =
            self.now.as_ref().map(|s| Wanted { track: s.track.clone(), from_ms: self.from_ms, piece: self.piece });
        let next = self.next.as_ref().map(|s| (s.turn, s.track.clone()));
        self.sh.stopped.store(now.is_none(), Release);
        self.sh.plan.post(Box::new(Plan { turn: self.turn, now, next }));
        self.wake.feeder();
        self.wake.cook();
    }
    /// Pause; or still a cut, because Voice may not have seen it yet
    fn quiet(&self) -> Mode {
        if self.mode == Mode::Cut {
            Mode::Cut
        } else {
            Mode::Pause
        }
    }
    fn halt(&mut self, m: Mode) {
        self.sync();
        if self.now.is_some() {
            self.mode = m;
            self.sh.want(self.turn, m);
        }
    }
}
