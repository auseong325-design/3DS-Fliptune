// SPDX-License-Identifier: MIT
use crate::mixer::{Mixer, Numbered};
use crate::shared::{Heard, Mode, Shared};
use crate::sound::{self, Mark, What};
use crate::speech::{Order, Speaker};
use crate::Wake;
use alloc::{boxed::Box, sync::Arc};
use core::sync::atomic::Ordering::*;
use ft_base::sync::{Rx, Tx};
use ft_dsp::chain::{Finish, Slide};
use ft_dsp::{eq::Eq, guise::Guise, Frame, Rate};

const BLOCK: usize = 256;
/// Pause, going on, another song
const FADE_MS: u64 = 12;
/// So much is always kept in hand, to fade out over it when nothing comes behind
const HOLD_MS: u64 = 8;
/// The last frames of a song wait so long for the next song, if somebody goes there
const WAIT_MS: u64 = 500;
/// Where the sound has to break off without a fade, its last value goes to zero over so many frames.
const FALL: u32 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flow {
    Still,
    Plays,
    /// Fades out over so many more frames, then stands still
    Sinks(u32),
}
/// What stands in the way of the sound
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    /// Nothing within reach
    None,
    /// The song is over, and what follows is not known or not ready
    Over,
    /// Nothing more has been made yet
    Dry,
}
/// From frame `from` of the output on, the ear is at this place.
#[derive(Clone, Copy, Default)]
struct Scene {
    from: u32,
    /// Music frames up to (but excluding) the beginning of this scene.
    played: u32,
    moves: bool,
    us: u64,
    turn: u32,
    ended: bool,
    dry: bool,
}
/// Takes the music out of the ring as it is wanted, fades it, and knows where the ear is.
struct Music {
    sh: Arc<Shared>,
    ring: sound::Rx,
    out: Rate,
    fade: u32,
    hold: u32,
    start: u32,

    flow: Flow,
    /// The turn that is played, and the newest one that was claimed: the same, or the one behind the next gate
    turn: u32,
    claimed: u32,
    /// The newest gate that `look` found open; the sound up to the next one belongs together
    opened: u32,
    /// The song has been played to its end
    over: bool,
    /// The next frame is the first of its song and needs no fade
    clean: bool,
    /// The place in the song where it stands still, or that was marked last, in microseconds
    us: u64,
    /// It fades because nothing comes behind; at this frame the unwanted silence began
    drying: bool,
    dry: Option<u32>,
    /// How often that has happened in which song
    dried: (u32, u32),
    /// When the last wish got its first sound (as `count`), and how long the end of a song may wait for the next one
    asked: u32,
    wait: u32,
    envelope: Slide,
    eq: Eq,
    guise: Guise,
    /// The last frame, and how much is left of its way to zero
    last: Frame,
    fall: u32,

    /// Frames filled so far, and how many of them the ear has not heard
    count: u32,
    late: u32,
    /// The last changes, `scene` is the newest
    scenes: [Scene; 32],
    scene: usize,
    /// Microseconds of one frame, times 2^16
    tick: u64,
}
/// The last step before the ear, for the most important thread.
pub struct Voice {
    music: Music,
    wake: Arc<dyn Wake>,
    cap: u32,
    eq_set: u32,
    volume: Slide,
    volume_set: u32,
    mixer: Mixer,
    speaker: Speaker,
    finish: Finish,
    block: Box<[Frame; BLOCK]>,
    told: Heard,
}
impl Voice {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        sh: Arc<Shared>,
        wake: Arc<dyn Wake>,
        ring: sound::Rx,
        out: Rate,
        start: u32,
        cues: Rx<crate::mixer::Request>,
        old_banks: Tx<Numbered>,
        old_speech: Tx<Order>,
    ) -> Self {
        let (cap, hold) = (ring.cap(), out.frames(HOLD_MS) as u32);
        Voice {
            music: Music {
                sh,
                ring,
                out,
                fade: out.frames(FADE_MS) as u32,
                hold,
                start,
                flow: Flow::Still,
                turn: 0,
                claimed: 0,
                opened: 0,
                over: false,
                clean: false,
                us: 0,
                drying: false,
                dry: None,
                dried: (0, 0),
                asked: 0,
                wait: out.frames(WAIT_MS) as u32,
                envelope: Slide::at(0.0),
                eq: Eq::new(out.f64() as f32),
                guise: Guise::new(out.f64() as f32),
                last: [0.0; 2],
                fall: 0,
                count: 0,
                late: 0,
                scenes: Default::default(),
                scene: 0,
                tick: ((out.den as u64 * 1_000_000) << 16) / out.num as u64,
            },
            wake,
            cap,
            eq_set: 0,
            volume: Slide::at(1.0),
            volume_set: 0,
            mixer: Mixer::new(cues, old_banks, out),
            speaker: Speaker::new(old_speech, out),
            finish: Finish::new(),
            block: Box::new([[0.0; 2]; BLOCK]),
            told: Heard::default(),
        }
    }
    /// The next moment of sound for the output. Returns false when it is pure silence and will stay so until somebody wants
    /// something: the output may rest until `Wake::voice`.
    pub fn fill(&mut self, out: &mut [[i16; 2]]) -> bool {
        let m = &mut self.music;
        if let Some((v, ms, from_silence)) = m.sh.tone.volume(&mut self.volume_set) {
            if from_silence {
                self.volume = Slide::at(0.0);
            }
            self.volume.go(v, m.out.frames(ms as u64) as u32);
        }
        if let Some(db) = m.sh.tone.eq(&mut self.eq_set) {
            m.eq.set(&db);
        }
        m.guise.set(m.sh.tone.guise());
        self.mixer.orders(&m.sh);
        self.speaker.orders(&m.sh);
        let mut busy = false;
        for out in out.chunks_mut(BLOCK) {
            let x = &mut self.block[..out.len()];
            busy |= m.fill(x);
            self.volume.run(x);
            busy |= self.mixer.sounds() | self.speaker.sounds();
            self.speaker.mix(x, &m.sh);
            self.mixer.mix(x);
            self.finish.run(x, out);
        }
        if m.sh.cook_noted(m.ring.fill()) {
            self.wake.cook();
        }
        // what the ear has not reached yet still has to be told
        busy |= self.publish(busy);
        busy
    }
    /// Tells how much of what was filled has not been heard yet, for the clock. Best right after every `fill`.
    pub fn late(&mut self, frames: u32) {
        self.music.late = frames;
        self.publish(true);
    }
    /// Is music wanted, and some of it still to come? Then `fill` never lets the output rest. Whoever does rest may ask again
    /// from time to time: a call that was lost must not cost the music.
    pub fn expects(&self) -> bool {
        let m = &self.music;
        let (turn, mode) = m.sh.wish();
        mode == Mode::Run && (turn > m.claimed || m.sh.follows())
    }
    /// For `tools/desk`: a button or a toy sounds beside the music.
    pub fn rings(&self) -> bool {
        self.mixer.sounds()
    }
    /// The same as `Cook::hurry`, for the thread that always runs in time.
    pub fn hurry(&self) -> u8 {
        self.music.sh.hurry(self.music.ring.fill(), self.cap)
    }
    /// The music as it was filled last
    #[cfg(test)]
    pub(crate) fn raw(&self, out: &mut [Frame]) {
        self.music.sh.tap.read(out);
    }
    /// As if so many frames of silence had been filled
    #[cfg(test)]
    pub(crate) fn wind(&mut self, frames: u32) {
        self.music.count = self.music.count.wrapping_add(frames);
    }
    /// Tells where the ear is. True: it has not arrived at the last change.
    fn publish(&mut self, sounds: bool) -> bool {
        let m = &self.music;
        self.speaker.tell(&m.sh, m.late);
        let (h, more) = m.heard();
        m.sh.tap.heard(m.late, !sounds && !more);
        if h != self.told {
            m.sh.ear.write(h);
            if (h.turn, h.ended) != (self.told.turn, self.told.ended) {
                self.wake.main();
            }
            self.told = h;
        }
        more
    }
}

impl Music {
    /// Returns false when it is silent and nothing will come by itself.
    fn fill(&mut self, x: &mut [Frame]) -> bool {
        self.fill_from(x, 0)
    }
    fn fill_from(&mut self, x: &mut [Frame], mut i: usize) -> bool {
        while i < x.len() {
            let (turn, mode) = self.sh.wish();
            let room = (x.len() - i) as u32;
            if mode == Mode::Cut {
                self.halt();
                self.fall = 0;
            }
            let n = match self.flow {
                Flow::Still => {
                    if self.ready(turn, mode) {
                        self.begin();
                        continue;
                    }
                    let s = &self.scenes[self.scene];
                    // Of the song before, if this one waits for more sound. And what follows may be named only after the end:
                    // nobody rings when its sound is there.
                    let ended = s.ended && s.turn == turn.max(self.turn) && !self.sh.follows();
                    // A cut can arrive after play() committed a short prefix.
                    // Clear the rest immediately, but never tell the device or
                    // the tap that this entire block was silent.
                    let falling = self.silence(&mut x[i..]);
                    return i != 0 || falling || mode == Mode::Run && !ended;
                }
                Flow::Plays if turn > self.claimed || mode != Mode::Run => {
                    let n = self.look(self.fade).0;
                    self.sink(n);
                    continue;
                }
                Flow::Plays => match self.look(room + self.hold) {
                    (_, Stop::None) => room,
                    (n, Stop::Over) if !self.sh.follows() => {
                        if n == 0 {
                            self.halt();
                            continue;
                        }
                        n.min(room)
                    }
                    (n, _) if n > self.hold => (n - self.hold).min(room),
                    (n, _) => {
                        self.drying = true;
                        self.sink(n);
                        continue;
                    }
                },
                Flow::Sinks(left) => left.min(room),
            };
            self.play(&mut x[i..i + n as usize]);
            i += n as usize;
            if let Flow::Sinks(left) = self.flow {
                self.flow = Flow::Sinks(left - n);
                if left == n {
                    self.halt();
                }
            }
        }
        true
    }
    /// Fades out over the next `n` frames.
    fn sink(&mut self, n: u32) {
        self.envelope.go(0.0, n);
        self.flow = Flow::Sinks(n);
        if n == 0 {
            self.halt();
        }
    }
    /// The sound ends here, for now.
    fn halt(&mut self) {
        if self.flow != Flow::Still {
            self.us = self.place();
            self.flow = Flow::Still;
            self.fall = FALL;
            self.dry = self.drying.then_some(self.count);
            if self.drying {
                self.dried = (self.turn, if self.dried.0 == self.turn { self.dried.1 + 1 } else { 1 });
            }
            self.sh.sounds.store(self.drying, Relaxed);
            self.scene(Scene { us: self.us, dry: self.drying, ..Default::default() });
            self.drying = false;
        }
    }
    /// Silence for `x`. True: the last value is still falling.
    fn silence(&mut self, x: &mut [Frame]) -> bool {
        x.fill([0.0; 2]);
        self.sh.tap.write(x);
        self.count = self.count.wrapping_add(x.len() as u32);
        // The counter goes round after a day; in the same scene of silence only its age would grow.
        let s = &mut self.scenes[self.scene];
        if self.count.wrapping_sub(s.from) > 1 << 30 {
            s.from = self.count.wrapping_sub(1 << 29);
        }
        let falls = self.fall > 0;
        for f in x.iter_mut().take(self.fall as usize) {
            self.fall -= 1;
            let k = self.fall as f32 * (1.0 / FALL as f32);
            *f = [self.last[0] * k * k, self.last[1] * k * k];
        }
        falls
    }
    /// May the sound begin now?
    fn ready(&mut self, turn: u32, mode: Mode) -> bool {
        if turn > self.claimed && !self.find(turn) {
            return false;
        }
        if mode != Mode::Run {
            self.dry = None;
            return false;
        }
        // Music that comes slower than it is heard breaks off again and again. Rather a few seconds of it and then a longer rest
        // than a stammer, which would also keep Cook before the screens all the time.
        // But when Cook is asleep there will be no more: all of a short last song is here, or half of the ring.
        let often = self.dried.0 == self.turn && self.dried.1 > 1 && self.sh.cook_below.load(Relaxed) == 0;
        let enough = if often { (self.ring.cap() / 4 * 3).max(self.start) } else { self.start };
        match self.look(enough) {
            (_, Stop::None) => true,
            (_, Stop::Dry) => false,
            // The very end of a song, and the next one is on its way: alone these few frames would be over before it is here, and
            // Cook would have to go before the screens for it.
            (_, Stop::Over) if self.sh.follows() && self.count.wrapping_sub(self.asked) < self.wait => false,
            (0, Stop::Over) => {
                self.marks(); // a song without a single frame has a turn all the same
                let ended = !self.sh.follows();
                if ended {
                    self.dry = None;
                }
                let s = self.scenes[self.scene];
                if (s.turn, s.ended) != (self.turn, ended) {
                    self.scene(Scene { us: self.us, ended, dry: !ended, ..Default::default() });
                }
                false
            }
            (_, Stop::Over) => true,
        }
    }
    fn begin(&mut self) {
        if let Some(at) = self.dry.take() {
            self.sh.dry.fetch_add(self.out.ms(self.count.wrapping_sub(at) as u64).max(1) as u32, Relaxed);
        }
        self.flow = Flow::Plays;
        self.sh.sounds.store(true, Relaxed);
        self.scene(Scene { us: self.us, moves: true, ..Default::default() });
        self.marks();
        self.envelope = Slide::at(if self.clean { 1.0 } else { 0.0 });
        self.envelope.go(1.0, self.fade);
    }
    /// Throws away what is older than this turn. True: its beginning is there.
    fn find(&mut self, turn: u32) -> bool {
        loop {
            let old = self.ring.fill(); // first the frames, then the marks that speak of them
            let Some((d, m)) = self.ring.mark(0) else {
                self.ring.skip(old);
                return false;
            };
            match m.what {
                What::Start { clean } if m.turn == turn => {
                    self.ring.skip(d);
                    self.ring.drop_mark();
                    (self.turn, self.claimed, self.clean, self.us) = (turn, turn, clean, m.us);
                    self.over = false;
                    self.dry = None;
                    self.asked = self.count;
                    self.eq.reset();
                    self.guise.reset();
                    return true;
                }
                // The wish has changed since it was read here, and Cook was quick.
                What::Start { .. } if m.turn > turn => return false,
                What::Gate if m.turn > self.claimed && !self.given_up(&m) => {
                    self.ring.skip(d);
                    return false;
                }
                _ => self.ring.drop_mark(),
            }
        }
    }
    /// Nobody goes through this gate any more, and Cook knows it.
    fn given_up(&self, m: &Mark) -> bool {
        m.turn <= self.sh.void.load(Acquire)
    }
    /// How many of the next `reach` frames can be played, and what stops them. Begins the follower when it is that near.
    fn look(&mut self, reach: u32) -> (u32, Stop) {
        let mut fill = self.ring.fill(); // first the frames, then the marks that speak of them
        let mut over = self.over.then_some(0);
        for i in 0.. {
            let Some((d, m)) = self.ring.mark(i) else { break };
            if d > fill {
                fill = self.ring.fill();
            }
            if d >= reach {
                break;
            }
            match m.what {
                What::Gate => {
                    // After a jump Cook leaves the sound of the follower lying behind its gate; `void` before `wish`.
                    if self.given_up(&m) && self.sh.wish().0 <= self.claimed {
                        self.opened = self.opened.max(m.turn);
                    }
                    if m.turn > self.opened {
                        let enough = fill >= reach || self.sh.over.load(Acquire) >= m.turn;
                        let named = self.sh.names(m.turn);
                        if named && enough && d > self.hold + BLOCK as u32 {
                            return (reach, Stop::None); // so far away it can still be changed
                        }
                        if !enough || !self.sh.claim(m.turn) {
                            // if it is not to follow any more, Cook brings back the last frames of this song
                            return (d, if named || over.is_some() { Stop::Over } else { Stop::Dry });
                        }
                        (self.claimed, self.opened) = (m.turn, m.turn);
                    }
                    if m.turn <= self.claimed {
                        over = None;
                    }
                    fill = self.ring.fill(); // another one, if this gate was given up
                }
                What::Over => over = Some(d),
                What::Start { .. } => return (d, Stop::Dry),
                What::Begin | What::Here => {}
            }
        }
        match over {
            Some(d) => (d, Stop::Over),
            None if fill >= reach => (reach, Stop::None),
            None => (fill, Stop::Dry),
        }
    }
    /// Plays the next frames, which `look` has found.
    fn play(&mut self, x: &mut [Frame]) {
        let mut i = 0;
        while i < x.len() {
            let n = (self.marks() as usize).min(x.len() - i);
            self.ring.take(&mut x[i..i + n]);
            self.clean = false;
            self.count = self.count.wrapping_add(n as u32);
            i += n;
        }
        self.sh.tap.write(x);
        self.eq.run(x);
        self.guise.run(x);
        self.envelope.run(x);
        self.last = x[x.len() - 1];
    }
    /// Passes the marks at the next frame. Returns how far away the first one behind them is.
    fn marks(&mut self) -> u32 {
        while let Some((d, m)) = self.ring.mark(0) {
            match m.what {
                _ if d > 0 => return d,
                What::Start { .. } => break,
                What::Gate if m.turn > self.opened => break,
                What::Begin | What::Here => {
                    (self.turn, self.us) = (m.turn, m.us);
                    self.clean = m.what == What::Begin && m.us == 0;
                    if self.flow != Flow::Still {
                        self.scene(Scene { us: m.us, moves: true, ..Default::default() });
                    }
                }
                What::Gate => self.over &= m.turn > self.claimed,
                What::Over => self.over = true,
            }
            self.ring.drop_mark();
        }
        u32::MAX
    }
    fn scene(&mut self, s: Scene) {
        let played = self.scenes[self.scene].total(self.count);
        if self.scenes[self.scene].from != self.count {
            self.scene = (self.scene + 1) % self.scenes.len();
        }
        self.scenes[self.scene] = Scene { from: self.count, played, turn: self.turn, ..s };
    }
    /// The place in the song of the next frame, in microseconds
    fn place(&self) -> u64 {
        self.scenes[self.scene].us(self.count, self.tick)
    }
    /// Where the ear is, and whether there are changes that it has not reached
    fn heard(&self) -> (Heard, bool) {
        let ear = self.count.wrapping_sub(self.late);
        let n = self.scenes.len();
        let back = (0..n - 1).find(|i| ear.wrapping_sub(self.scenes[(self.scene + n - i) % n].from) as i32 >= 0);
        let s = &self.scenes[(self.scene + n - back.unwrap_or(n - 1)) % n];
        // A corrected device latency can momentarily move the reported ear backwards.
        // Never count that interval twice, or count the pre-roll before the first scene.
        let heard = s.total(ear);
        if back.is_some() && (heard.wrapping_sub(self.sh.music_frames.load(Relaxed)) as i32) > 0 {
            self.sh.music_frames.store(heard, Relaxed);
        }
        let ms = (s.us(ear, self.tick) / 1000) as u32;
        (Heard { turn: s.turn, ms, ended: s.ended, dry: s.dry }, back != Some(0))
    }
}
impl Scene {
    fn total(&self, at: u32) -> u32 {
        self.played.wrapping_add(if self.moves { at.wrapping_sub(self.from) } else { 0 })
    }
    fn us(&self, at: u32, tick: u64) -> u64 {
        self.us + if self.moves { (at.wrapping_sub(self.from) as u64 * tick) >> 16 } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use crate::tests::{all_of, track, Desk, Tape};
    #[test]
    fn hard_cut_partway_through_a_block_preserves_its_audible_prefix() {
        // Repeat precisely the timing of a cut arriving between two trips
        // around the render loop. The first track ends 130 frames into the block.
        const END: usize = 130;
        let mut d = Desk::new([(1, Tape { frames: END as u64, start: 0, ..Default::default() })]);
        d.e.control.play(track(1), 0, true);
        d.work();
        let mut x = [[0.0; 2]; super::BLOCK];
        assert!(d.e.voice.music.fill(&mut x[..END]));
        assert_eq!(crate::tests::code(x[END - 1]), (1, END as u64 - 1));
        d.e.control.cut();
        let busy = d.e.voice.music.fill_from(&mut x, END);
        d.e.voice.publish(busy);
        assert!(busy, "a block containing music cannot be discarded as silence");
        let mut heard = [[0.0; 2]; super::BLOCK];
        assert_eq!(d.e.control.heard(&mut heard), super::BLOCK);
        assert_eq!(crate::tests::code(heard[END - 1]), (1, END as u64 - 1));
        assert!(heard[END..].iter().all(|&frame| frame == [0.0; 2]));
        assert!(!d.e.voice.fill(&mut [[0; 2]; super::BLOCK]));
    }

    #[test]
    fn listening_follows_the_output_across_tracks_and_ignores_silence_and_seeks() {
        let tapes =
            [(1, Tape { frames: 120_000, ..Default::default() }), (2, Tape { frames: 120_000, ..Default::default() })];
        let mut d = Desk::new(tapes);
        d.run(100);
        assert_eq!(d.e.control.music_ms(), 0);
        d.e.control.play(track(1), 0, true);
        d.run(250);
        d.e.control.pause();
        d.run(100);
        let first = d.e.control.music_ms();
        assert!((190..320).contains(&first), "{first}");
        d.run(300);
        assert_eq!(d.e.control.music_ms(), first);
        d.e.control.seek(1_600);
        d.e.control.resume();
        d.run(180);
        d.e.control.play(track(2), 900, true);
        d.run(180);
        let extra = d.e.control.music_ms() - first;
        assert!((250..380).contains(&extra), "{extra}");
    }
    /// Between two looks at the wish this thread may be put aside for so long that the next song is there already.
    #[test]
    fn a_wish_that_was_read_too_early() {
        let tapes = [(2, Tape { frames: 3_000, ..Default::default() })];
        let mut d = Desk::new(tapes.clone());
        d.e.control.play(track(1), 0, true);
        let old = d.e.voice.music.sh.wish().0;
        d.e.control.play(track(2), 0, true);
        d.work();
        assert!(!d.e.voice.music.find(old));
        d.run(500);
        assert_eq!(all_of(&tapes, &d), []);
    }
}
