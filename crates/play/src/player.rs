// SPDX-License-Identifier: MIT
//! The rules of listening. Row by row they are in `tests/rules.rs`.
//!
//! `ask` and `fact` only change what is wanted. `settle` then compares it with what was ordered before and orders the
//! difference, so nothing is ordered twice and nothing that is forbidden is ever ordered.
use crate::{Id, Names, Origin, Queue, Repeat, Saved};
use alloc::vec::Vec;
use ft_base::{Error, Rd, Res, Wr};

/// A plug that goes in is in when the contact has held for so long.
const PLUG_MS: u64 = 1_000;
/// `Prev` goes to the song before within so many milliseconds, later to the beginning.
const PREV_MS: u32 = 3_000;
/// A song that got this far can be played.
const PLAYS_MS: u32 = 2_000;
/// Songs in a row that cannot be played before it stops.
const FAILS: usize = 5;
const SAVE_MS: u64 = 30_000;
/// The place somebody has jumped to is kept so long after the last jump: it was looked for, and an empty battery asks nobody.
const JUMPED_MS: u64 = 5_000;
/// The sleep timer ends with a fade of this length.
const FADE_MS: u64 = 20_000;
/// After the timer has paused the music the loudness goes back so much later, when the end of the sound cannot be heard any more.
/// A timer that is taken back brings it back within the same time.
const LOUD_MS: u32 = 500;
/// The shortest piece that A and B can hold.
const AB_MS: u32 = 250;
/// For so long after a jump the engine may still tell the old position.
const JUMP_MS: u64 = 1_500;
/// So near to the end of a song the engine may be in the next one already: it is a little ahead of the ear.
const END_MS: u32 = 500;

/// The single switch on a wired headset is independent of the shoulder buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadsetKey {
    PlayPause,
    Next,
    Previous,
}
/// What somebody wants.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// `at` outside of the list: the first song, or with shuffle any of them
    Start {
        songs: Vec<Id>,
        at: usize,
        from: Origin,
    },
    /// Replace the whole queue with the songs picked for this run.
    PlayPicked(Vec<Id>),
    /// A row of the queue. The present one only goes on.
    Go(usize),
    Toggle,
    Pause,
    Resume,
    /// Have the present song loaded, paused: a quick start after `restore`
    Ready,
    /// `Next` and `Prev` leave a paused player paused.
    Next,
    /// To the beginning when more than 3 s are gone, else the song before
    Prev,
    Seek(u32),
    /// Forwards or backwards by milliseconds, stays inside the song
    SeekBy(i32),
    Push(Id),
    Unpush(Id),
    Append(Vec<Id>),
    Remove(usize),
    Shift(usize, usize),
    /// The side of a tape that plays has been changed: these are its songs now
    Relist(Vec<Id>),
    Clear,
    Shuffle(bool),
    Repeat(Repeat),
    /// First call sets A, second B, third takes both away
    Ab,
    /// Stop after so many minutes (fades out over the last 20 s), or at the end of the song
    Sleep(Option<Sleep>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sleep {
    Minutes(u16),
    EndOfSong,
}
/// What happened.
#[derive(Clone, Debug, PartialEq)]
pub enum Fact {
    /// From the engine
    Began(Id),
    Finished(Id),
    Failed(Id),
    /// Position, a few times a second
    At {
        ms: u32,
        len_ms: u32,
    },
    /// The lid: true = closed
    Lid(bool),
    /// The contact of the socket as it is read, it bounces while a plug goes in. In counts after a second, out at once.
    Plug(bool),
    /// The HOME menu takes the console, and gives it back. If the lid or the plug have changed meanwhile, say so before `Back`.
    Away,
    Back,
    /// The console is about to sleep, and woke up
    Asleep,
    Awake,
    /// Nothing special, time goes by
    Tick,
}
/// What has to be done, in this order.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// The follower has to be named again after it, a piece that was repeated is forgotten.
    Play {
        id: Id,
        from_ms: u32,
        run: bool,
    },
    /// What the engine should have ready behind the present song
    Follow(Option<Id>),
    Pause,
    Resume,
    /// Pause without a fade: the headphones came out
    Cut,
    Seek(u32),
    Stop,
    Ab(Option<(u32, u32)>),
    /// Loudness for the sleep timer, 0 to 1, over so many milliseconds. Music that is paused does not slide, so it is told
    /// anew when it goes on.
    Fade(f32, u32),
    /// May the console sleep when the lid is closed?
    MaySleep(bool),
    /// Both screens
    Lights(bool),
    /// The place is worth writing down now (nothing will be heard for a while, or the song changed)
    Save,
    Tell(Notice),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The song could not be played and was skipped
    Skipped(Id),
    /// Several in a row could not be played, so it stopped
    GaveUp,
    /// There is no memory for so many songs: the queue stays as it was
    NoRoom,
    /// Pushed in as the next one, taken out again
    Pushed(Id),
    Unpushed(Id),
    /// Paused because the headphones came out
    PlugOut,
    /// Minutes; 0: at the end of the song
    SleepSet(u16),
    SleepOff,
    /// Milliseconds
    A(u32),
    B(u32),
    AbOff,
}

/// The present song on its way through the engine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    /// The engine has nothing
    #[default]
    Idle,
    /// Another song, or the same one again: still to be ordered
    New,
    /// Ordered, not heard yet
    Coming,
    Heard,
    /// Failed; the engine goes on with the one that follows
    Over,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Timer {
    At(u64),
    EndOfSong,
}
/// What was ordered last.
#[derive(Debug, Default)]
struct Told {
    /// The present song when somebody was last heard
    song: Option<Id>,
    loaded: bool,
    run: bool,
    /// `None`: it has begun, or the song was changed, and the follower has to be named again
    follow: Option<Option<Id>>,
    /// The engine forgets it with the song.
    piece: Option<(u32, u32)>,
    quiet: bool,
    may_sleep: bool,
    lights: bool,
}

/// Before the first order the console may sleep, both screens are lit, the loudness is 1 and the engine is empty.
#[derive(Debug, Default)]
pub struct Player {
    /// To look at. Changes go through `ask`, or the engine does not hear of them.
    pub queue: Queue,
    /// The owner wants to hear it
    on: bool,
    stage: Stage,
    ms: u32,
    /// 0: not known yet
    len_ms: u32,
    /// `ms` was chosen by the owner and has to be ordered
    jump: bool,
    /// Until then the engine may still tell a position from before the jump
    jumped: u64,
    a: Option<u32>,
    b: Option<u32>,
    /// Songs that could not be played since the last one that could, or since the owner did something
    fails: usize,
    /// The present song counts as one that can be played
    plays: bool,

    lid: bool,
    lid_keys: bool,
    away: bool,
    /// While HOME has the console and it played before: were the headphones in?
    back: Option<bool>,
    asleep: Option<u64>,
    plug: bool,
    /// Opt in to continuing on the speakers. A closed lid always takes priority.
    allow_speakers: bool,
    /// Since when the contact of the socket is closed
    contact: Option<u64>,
    /// The headphones came out: silence without a fade
    cut: bool,
    /// Unplugging and sleep deadlines also cancel a page's pending restart.
    stops: u32,

    timer: Option<Timer>,
    /// Not before then the loudness goes back to 1 by itself
    loud_at: u64,

    /// Something has changed since the last `Save`, and it should not wait
    dirty: bool,
    save: bool,
    saved_at: u64,
    /// A jump is waiting to be saved until then
    soon: Option<u64>,
    told: Told,
    tell: Vec<Notice>,
}
impl Player {
    pub fn new(queue: Queue) -> Self {
        let told = Told { song: queue.now(), may_sleep: true, lights: true, ..Told::default() };
        Player { queue, told, ..Player::default() }
    }
    /// The queue and the place in the song, at most 20 KB.
    pub fn save(&self, n: &dyn Names) -> Saved {
        let mut w = Wr::new();
        w.u32(self.ms).u64(self.queue.now().map_or(0, |id| n.mark(id)));
        self.queue.save(n, &mut w.data);
        Saved { data: w.data }
    }
    /// A player that stands where the last one was saved. It is silent and the engine is empty until somebody asks for music.
    pub fn restore(s: &Saved, n: &dyn Names) -> Res<Player> {
        let mut r = Rd::new(&s.data);
        let (ms, mark) = (r.u32le()?, r.u64le()?);
        let queue = match Queue::load(r.take(r.left())?, n) {
            // If even the rows do not fit, the saved position still belongs to
            // a known song. Report the shortage like any refused queue edit.
            Err(Error::NoMemory) => {
                let mut q = Queue::new(0);
                q.append(&[n.id(mark).ok_or(Error::NoMemory)?]);
                q.refused = true;
                q
            }
            other => other?,
        };
        let mut p = Player::new(queue);
        if p.queue.now().is_some_and(|id| n.mark(id) == mark) {
            p.ms = ms;
        }
        Ok(p)
    }

    /// `now` in milliseconds, only ever grows. Orders are added to `out`.
    pub fn ask(&mut self, now: u64, a: Ask, out: &mut Vec<Act>) {
        self.clock(now);
        // nothing starts or moves while the console is shut; what only changes the queue is all right
        let open = !(self.lid || self.away || self.asleep.is_some());
        let allowed = match a {
            Ask::Next | Ask::Prev => open || self.lid_keys && self.on,
            Ask::Start { .. } | Ask::PlayPicked(_) | Ask::Go(_) | Ask::Toggle | Ask::Resume | Ask::Ready => open,
            Ask::Seek(_) | Ask::SeekBy(_) | Ask::Ab => open,
            Ask::Pause | Ask::Sleep(_) => true,
            _ => {
                self.dirty = true;
                true
            }
        };
        if allowed {
            self.fails = 0;
            self.obey(now, a);
        }
        if self.queue.refused() {
            self.tell.push(Notice::NoRoom);
        }
        self.settle(now, out);
    }
    /// Accept controls from the jack only while the same plug is firmly seated.
    /// A timer expiring during a click must win over the delayed play command.
    pub fn headset(&mut self, now: u64, key: HeadsetKey, out: &mut Vec<Act>) {
        let stops = self.stops;
        self.clock(now);
        if self.plug && !self.away && self.asleep.is_none() && self.stops == stops && self.queue.now().is_some() {
            self.fails = 0;
            match key {
                HeadsetKey::PlayPause => self.on = !self.on,
                HeadsetKey::Next => self.step(true),
                // Three clicks always mean the preceding track, even after three seconds.
                HeadsetKey::Previous if self.queue.back().is_some() => self.turn(),
                HeadsetKey::Previous => self.seek(now, 0),
            }
        }
        self.settle(now, out);
    }
    fn obey(&mut self, now: u64, a: Ask) {
        match a {
            Ask::Start { songs, .. } if songs.is_empty() => {}
            Ask::Start { songs, at, from } => {
                self.queue.start(songs, at, from);
                if !self.queue.refused {
                    self.turn();
                    self.on = true;
                }
            }
            Ask::PlayPicked(songs) => {
                if self.queue.start_picked(songs) {
                    self.turn();
                    self.on = true;
                }
            }
            Ask::Go(i) => {
                let here = self.queue.now_row() == Some(i);
                if self.queue.go(i).is_some() {
                    self.on = true;
                    if !here {
                        self.turn();
                    }
                }
            }
            Ask::Toggle => self.on = !self.on,
            Ask::Resume => self.on = true,
            Ask::Pause => self.on = false,
            Ask::Ready => {
                if self.stage == Stage::Idle {
                    self.stage = Stage::New;
                }
            }
            Ask::Next => self.step(true),
            Ask::Prev => {
                if self.ms < PREV_MS && self.queue.back().is_some() {
                    self.turn();
                } else {
                    self.seek(now, 0);
                }
            }
            Ask::Seek(ms) => self.seek(now, ms),
            Ask::SeekBy(by) => {
                let to = self.ms.saturating_add_signed(by);
                // not over the end into the next song: the finger is still on the button
                let last = if self.len_ms > 0 { self.len_ms.saturating_sub(1_000) } else { u32::MAX };
                self.seek(now, if by > 0 { to.min(last).max(self.ms) } else { to });
            }
            Ask::Push(id) => {
                if !self.queue.is_pushed(id) {
                    self.queue.push(id);
                    if !self.queue.refused {
                        self.tell.push(Notice::Pushed(id));
                    }
                }
            }
            Ask::Unpush(id) => {
                if self.queue.is_pushed(id) {
                    self.queue.unpush(id);
                    self.tell.push(Notice::Unpushed(id));
                }
            }
            Ask::Append(ids) => self.queue.append(&ids),
            Ask::Remove(i) => {
                let last = self.queue.next().is_none();
                let present = self.queue.now_row() == Some(i);
                self.queue.remove(i);
                if present {
                    self.replaced(last);
                }
            }
            Ask::Shift(from, to) => self.queue.shift(from, to),
            Ask::Relist(songs) => {
                let end = self.queue.now_row().is_some_and(|i| i + 1 == self.queue.len());
                if self.queue.origin() == Origin::Tape && self.queue.relist(songs) {
                    self.replaced(end);
                }
            }
            Ask::Clear => self.queue.clear(),
            Ask::Shuffle(on) => self.queue.set_shuffle(on),
            Ask::Repeat(r) => self.queue.set_repeat(r),
            Ask::Ab => match (self.a, self.b) {
                (None, _) => {
                    self.a = Some(self.ms);
                    self.tell.push(Notice::A(self.ms));
                }
                (Some(a), None) if a.abs_diff(self.ms) >= AB_MS => {
                    self.a = Some(a.min(self.ms));
                    self.b = Some(a.max(self.ms));
                    self.tell.push(Notice::B(a.max(self.ms)));
                    if self.ending() {
                        self.stage = Stage::New;
                    }
                    self.ms = a.min(self.ms);
                    // the song has no end any more: the later wish counts
                    if self.timer.take_if(|t| *t == Timer::EndOfSong).is_some() {
                        self.tell.push(Notice::SleepOff);
                    }
                }
                (Some(_), None) => {}
                _ => self.ab_off(),
            },
            Ask::Sleep(s) => {
                let had = self.timer.take().is_some();
                match s {
                    Some(Sleep::Minutes(m @ 1..)) => {
                        self.timer = Some(Timer::At(now + m as u64 * 60_000));
                        self.tell.push(Notice::SleepSet(m));
                    }
                    Some(Sleep::EndOfSong) => {
                        self.timer = Some(Timer::EndOfSong);
                        self.tell.push(Notice::SleepSet(0));
                        if self.b.is_some() {
                            self.ab_off();
                        }
                    }
                    _ if had => self.tell.push(Notice::SleepOff),
                    _ => {}
                }
            }
        }
    }
    pub fn fact(&mut self, now: u64, f: Fact, out: &mut Vec<Act>) {
        if f == Fact::Awake && self.asleep.is_some() {
            // a plug that went in during the sleep has to hold from now on
            self.contact = self.contact.map(|_| now);
        }
        self.clock(now);
        match f {
            Fact::Began(id) => self.began(id),
            Fact::Finished(id) => self.finished(id),
            Fact::Failed(id) => self.failed(id),
            Fact::At { ms, len_ms } => self.at(now, ms, len_ms),
            Fact::Lid(closed) => {
                self.lid = closed;
                if closed {
                    self.back = None;
                    self.save = true;
                }
            }
            Fact::Plug(true) => {
                self.contact.get_or_insert(now);
            }
            Fact::Plug(false) => {
                self.contact = None;
                if self.plug {
                    // Even a plug put back before HOME returns must not restart the song.
                    self.back = None;
                    if self.pause_on_unplug() {
                        self.stops = self.stops.wrapping_add(1);
                        if self.on {
                            self.on = false;
                            self.cut = true;
                            self.tell.push(Notice::PlugOut);
                        }
                    }
                }
                self.plug = false;
            }
            Fact::Away => {
                if !self.away {
                    self.back = self.on.then_some(self.plug);
                }
                self.away = true;
                self.save = true;
            }
            Fact::Back => {
                self.away = false;
                if self.back.take() == Some(self.plug) && self.contact.is_some() == self.plug {
                    self.on = true;
                }
            }
            Fact::Asleep => {
                self.asleep = Some(now);
                self.back = None;
                self.save = true;
            }
            Fact::Awake => self.asleep = None,
            Fact::Tick => {}
        }
        self.settle(now, out);
    }

    /// What time alone brings.
    fn clock(&mut self, now: u64) {
        if let Some(since) = &mut self.asleep {
            // time that is slept through does not count
            if let Some(Timer::At(t)) = &mut self.timer {
                *t += now.saturating_sub(*since);
            }
            *since = now;
        }
        if self.contact.is_some_and(|since| now >= since + PLUG_MS) {
            self.plug = true;
        }
        if matches!(self.timer, Some(Timer::At(t)) if now >= t) {
            self.timer = None;
            self.stops = self.stops.wrapping_add(1);
            self.on = false;
            self.back = None;
            self.loud_at = now + LOUD_MS as u64;
        }
    }
    /// Milliseconds until time alone brings something: a `Fact::Tick` is wanted then. `None`: never.
    pub fn due(&self, now: u64) -> Option<u32> {
        let plug = self.contact.filter(|_| !self.plug).map(|since| since + PLUG_MS);
        let timer = match self.timer {
            Some(Timer::At(t)) if self.told.quiet || !self.on => Some(t),
            Some(Timer::At(t)) => Some(t.saturating_sub(FADE_MS)),
            _ => self.told.quiet.then_some(self.loud_at),
        };
        let save = self.dirty.then(|| self.save_by());
        [plug, timer, save].into_iter().flatten().min().map(|t| t.saturating_sub(now).min(u32::MAX as u64) as u32)
    }

    fn save_by(&self) -> u64 {
        let late = self.saved_at + SAVE_MS;
        self.soon.map_or(late, |soon| soon.min(late))
    }

    /// Another song is the present one, or the same one once more.
    fn turn(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::New;
        }
        self.ms = 0;
        self.len_ms = 0;
        self.jump = false;
        self.jumped = 0;
        self.a = None;
        self.b = None;
        self.plays = false;
        self.dirty = true;
    }
    /// On to the next song. After the last one: to the beginning of the list, paused.
    fn step(&mut self, user: bool) {
        if self.queue.advance(user).is_none() {
            self.queue.rewind();
            self.on = false;
        }
        self.turn();
    }
    /// The present song has gone out of the queue and another one stands in its place.
    fn replaced(&mut self, last: bool) {
        self.on &= !last;
        self.turn();
    }
    fn seek(&mut self, now: u64, ms: u32) {
        let ms = if self.len_ms > 0 { ms.min(self.len_ms) } else { ms };
        if ms == self.ms {
            return;
        }
        if self.a.zip(self.b).is_some_and(|(a, b)| !(a..b).contains(&ms)) {
            self.ab_off();
        }
        if self.ending() {
            self.stage = Stage::New;
        }
        self.ms = ms;
        self.dirty = true;
        self.jump = true;
        self.jumped = now + JUMP_MS;
        self.soon = Some(now + JUMPED_MS);
    }
    /// The engine may not be in this song any more. What is wanted of it has to be `Play` then, which names the song.
    fn ending(&self) -> bool {
        self.stage == Stage::Over
            || self.stage == Stage::Heard && self.len_ms > 0 && self.ms.saturating_add(END_MS) >= self.len_ms
    }
    fn ab_off(&mut self) {
        self.a = None;
        self.b = None;
        self.tell.push(Notice::AbOff);
    }

    fn began(&mut self, id: Id) {
        let (now, next) = (self.queue.now(), self.queue.next());
        match self.stage {
            Stage::Coming if now == Some(id) => self.stage = Stage::Heard,
            // the song before is over and the engine has gone on by itself
            Stage::Heard | Stage::Over if next == Some(id) || now != Some(id) => {
                let sleep = self.end_of_song();
                self.step(false);
                self.on &= !sleep;
                // otherwise it is a song that was taken back too late, and the right one has to be ordered
                if next == Some(id) && !sleep {
                    self.stage = Stage::Heard;
                    self.told.follow = None;
                    self.told.piece = None;
                }
            }
            // left over from before the last order
            _ => {}
        }
    }
    fn finished(&mut self, id: Id) {
        if self.queue.now() != Some(id) || self.idle() {
            return;
        }
        if self.fails >= FAILS {
            return self.give_up();
        }
        let sleep = self.end_of_song();
        self.step(false);
        self.on &= !sleep;
    }
    /// The present song was heard to its end. True: that was what the sleep timer waited for.
    fn end_of_song(&mut self) -> bool {
        if self.stage == Stage::Heard && !self.plays {
            self.fails = 0;
        }
        let sleep = self.timer.take_if(|t| *t == Timer::EndOfSong).is_some();
        if sleep {
            self.stops = self.stops.wrapping_add(1);
        }
        sleep
    }
    fn failed(&mut self, id: Id) {
        if self.idle() {
            return;
        }
        if self.queue.now() == Some(id) && self.stage != Stage::Over {
            self.tell.push(Notice::Skipped(id));
            self.fails += !self.plays as usize;
            if self.fails >= FAILS.min(self.queue.len()) {
                self.give_up();
            } else if self.on && self.queue.repeat() != Repeat::One && self.follower().is_some() {
                self.stage = Stage::Over;
            } else {
                // a torn song ends where it breaks off, for the sleep timer as well
                let sleep = self.plays && self.end_of_song();
                self.step(true);
                self.on &= !sleep;
            }
        } else if self.queue.next() == Some(id) {
            // found out ahead of time, or right behind another one that failed
            self.tell.push(Notice::Skipped(id));
            self.fails += 1;
            self.queue.pass();
            if self.stage == Stage::Over {
                if self.fails >= FAILS {
                    self.give_up();
                } else {
                    self.step(false);
                }
            }
        }
    }
    fn give_up(&mut self) {
        self.step(true);
        self.on = false;
        self.stage = Stage::Idle;
        self.fails = 0;
        self.tell.push(Notice::GaveUp);
    }
    /// The engine has nothing of what is wanted now.
    fn idle(&self) -> bool {
        matches!(self.stage, Stage::Idle | Stage::New)
    }
    fn at(&mut self, now: u64, ms: u32, len_ms: u32) {
        if !matches!(self.stage, Stage::Heard | Stage::Over) || now < self.jumped && ms.abs_diff(self.ms) > 2_000 {
            return;
        }
        self.jumped = 0;
        self.dirty |= ms != self.ms;
        self.ms = ms;
        self.len_ms = len_ms;
        if ms >= PLAYS_MS && !self.plays {
            self.plays = true;
            self.fails = 0;
        }
    }
    /// What the engine should go on with by itself.
    fn follower(&self) -> Option<Id> {
        let stop = self.timer == Some(Timer::EndOfSong) || self.fails >= FAILS;
        self.queue.next().filter(|_| !stop)
    }

    /// Orders what is different from what was ordered before.
    fn settle(&mut self, now: u64, out: &mut Vec<Act>) {
        if self.queue.is_empty() {
            self.stage = Stage::Idle;
            self.on = false;
        }
        // whatever anybody wants: a closed console plays through headphones or not at all
        if self.away || self.asleep.is_some() || self.lid && !self.plug {
            self.on = false;
        }
        self.save |= self.told.run && !self.on || self.told.song != self.queue.now();
        self.told.song = self.queue.now();

        let fade = match self.timer {
            Some(Timer::At(t)) if t <= now + FADE_MS => Some(t.saturating_sub(now) as u32),
            _ => None,
        };
        match fade {
            Some(left) if self.on && !(self.told.quiet && self.told.run) => {
                out.push(Act::Fade(0.0, left));
                self.told.quiet = true;
            }
            None if self.told.quiet && (self.on || now >= self.loud_at) => {
                out.push(Act::Fade(1.0, if self.told.run { LOUD_MS } else { 0 }));
                self.told.quiet = false;
            }
            _ => {}
        }
        let piece = self.a.zip(self.b);
        if self.idle() {
            if let Some(id) = self.queue.now().filter(|_| self.on || self.stage == Stage::New) {
                out.push(Act::Play { id, from_ms: self.ms, run: self.on });
                self.stage = Stage::Coming;
                self.told.loaded = true;
                self.told.follow = None;
                self.told.piece = None;
            } else if self.told.loaded {
                out.push(Act::Stop);
                self.told.loaded = false;
            }
        } else {
            if self.told.piece.is_some() && self.told.piece != piece {
                out.push(Act::Ab(None));
                self.told.piece = None;
            }
            if self.jump {
                out.push(Act::Seek(self.ms));
            }
            if self.told.run != self.on {
                out.push(match self.on {
                    true => Act::Resume,
                    false if self.cut => Act::Cut,
                    false => Act::Pause,
                });
            }
        }
        self.told.run = self.on;
        self.jump = false;
        self.cut = false;
        if self.told.loaded {
            let follow = self.follower();
            if self.told.follow != Some(follow) {
                out.push(Act::Follow(follow));
                self.told.follow = Some(follow);
            }
            if self.told.piece != piece {
                out.push(Act::Ab(piece));
                self.told.piece = piece;
            }
        }
        // before the console may sleep, or it sleeps first
        if self.dirty && (self.save || now >= self.save_by()) {
            out.push(Act::Save);
            self.dirty = false;
            self.saved_at = now;
            self.soon = None;
        }
        self.save = false;
        let may_sleep = !(self.on && self.plug);
        if self.told.may_sleep != may_sleep {
            out.push(Act::MaySleep(may_sleep));
            self.told.may_sleep = may_sleep;
        }
        if self.told.lights == self.lid {
            out.push(Act::Lights(!self.lid));
            self.told.lights = !self.lid;
        }
        out.extend(self.tell.drain(..).map(Act::Tell));
    }

    /// The owner wants it to play (it may still be loading)
    pub fn playing(&self) -> bool {
        self.on
    }
    /// Changes even when the song is temporarily paused by a page.
    pub fn stops(&self) -> u32 {
        self.stops
    }
    pub fn ab(&self) -> (Option<u32>, Option<u32>) {
        (self.a, self.b)
    }
    /// Milliseconds until the timer ends the music
    pub fn sleep_left(&self, now: u64) -> Option<u32> {
        match self.timer? {
            Timer::At(t) => Some(t.saturating_sub(now) as u32),
            Timer::EndOfSong => (self.len_ms > 0).then(|| self.len_ms.saturating_sub(self.ms)),
        }
    }
    /// It stops when this song is over.
    pub fn after_song(&self) -> bool {
        self.timer == Some(Timer::EndOfSong)
    }
    /// With the lid closed, L and R may go to the song before and the next one, nothing else. Off: they are ignored.
    pub fn set_lid_keys(&mut self, on: bool) {
        self.lid_keys = on;
    }
    /// Change what happens at the next unplug. Never start or stop by changing the setting.
    pub fn set_pause_on_unplug(&mut self, pause: bool) {
        self.allow_speakers = !pause;
    }
    /// The sound output and the other players must use the same rule as the queue.
    pub fn pause_on_unplug(&self) -> bool {
        self.lid || !self.allow_speakers
    }
    /// The place to come back to
    pub fn place(&self) -> Option<(Id, u32)> {
        Some((self.queue.now()?, self.ms))
    }
    /// The first index has no match for the opening song. Replace the queue and position,
    /// keeping the socket and sleep clock live. Return whether playback is still wanted.
    pub fn replace_at_start(&mut self, now: u64, mut loaded: Player) -> bool {
        self.clock(now);
        let resume = self.on;
        (loaded.contact, loaded.plug) = (self.contact, self.plug);
        loaded.allow_speakers = self.allow_speakers;
        (loaded.timer, loaded.stops) = (self.timer, self.stops);
        (loaded.loud_at, loaded.told.quiet) = (self.loud_at, self.told.quiet);
        *self = loaded;
        resume
    }
    /// The whole queue takes the place of what was there of it. The song at the ear is the same, and so it plays on.
    pub fn widen(&mut self, now: u64, whole: Queue, out: &mut Vec<Act>) {
        self.clock(now);
        self.queue = whole;
        self.dirty = true;
        self.settle(now, out);
    }
    /// A new library: other numbers for the same songs, some may be gone. Facts from the engine have to carry the new numbers
    /// from now on; `Tags` does that.
    pub fn renumber(&mut self, now: u64, new: &dyn Fn(Id) -> Option<Id>, out: &mut Vec<Act>) {
        self.clock(now);
        let last = self.queue.next().is_none();
        let gone = self.queue.now().is_some_and(|id| new(id).is_none());
        self.queue.renumber(new);
        self.told.song = self.told.song.and_then(new);
        if let Some(Some(id)) = self.told.follow {
            self.told.follow = new(id).map(Some);
        }
        if gone {
            self.replaced(last);
        }
        self.dirty = true;
        self.settle(now, out);
    }
}
