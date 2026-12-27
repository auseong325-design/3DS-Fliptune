// SPDX-License-Identifier: GPL-3.0-only
//! One made-up console with the player running in it: what the app does on a real one (threads, sound output, buttons, lid,
//! HOME, sleep), and a look at every law after everything that happens.
use crate::card::{Card, Watch, What};
use crate::codecs::Slowed;
use crate::cost::{self, Costs};
use crate::made::{self, Ear, Stretch, Tunes, PLAIN};
use crate::marks;
use crate::mem::{count_for, Count};
use crate::senses::{Lens, Mike, Senses};
use crate::shelf::Shelf;
use crate::sim::{me, Ns, Off, Quick, Sim, Who, MS, SEC};
use crate::trace::{time, Law, Trace};
use ft_base::{Date, Files, Res, Rng, Step};
use ft_draw::{Cmd, Group, List, Upload};
use ft_dsp::Rate;
use ft_engine::{Cook, Decoders, Feeder, Now, State, Voice, Wake};
use ft_shell::share::Share;
use ft_shell::{Console, Happened, Kept, Os, Wishes, Worker};
use ft_view::{Input, Intent, Keys};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, Once, Weak};

const LONG: Ns = 1 << 60;
/// 59.834 pictures in a second
const PICTURE: Ns = 16_712_900;
/// Pieces the output holds. The app has six in hand with the DSP; with half of that everything has to work as well.
const HOLD: usize = 3;
/// How long the speakers may still sound after the plug came out, and after the lid went down: the app asks for the lid only
/// ten times in a second, and then lets the sound of a button end within a quarter of a second
const PLUG_GRACE: Ns = 60 * MS;
const LID_GRACE: Ns = 150 * MS;
/// The click of a button may end behind a closed lid, music may not.
const CLICK_GRACE: Ns = 600 * MS;

/// The player as the main thread sees it: the real one, or a bare one without screens.
pub trait Face {
    fn frame(&mut self, i: &Input) -> Wishes;
    fn happened(&mut self, h: Happened);
    /// As if somebody had chosen it on the screens
    fn wants(&mut self, i: Intent);
    fn now(&self) -> Now;
    /// Somebody wants to hear it, it may still be loading.
    fn playing(&self) -> bool;
    /// The tone is not changed and no piece of a song repeated. Otherwise the ear cannot measure places.
    fn as_recorded(&self) -> bool {
        true
    }
    /// The small radio plays it: nothing that is as slow as the made-up songs comes through.
    fn as_radio(&self) -> bool {
        false
    }
    /// Songs in the lists, and whether the whole card has been looked at
    fn listed(&self) -> (usize, bool) {
        (0, false)
    }
    /// Songs read and songs found, as the screens say it while the card is read
    fn reading(&self) -> Option<(u32, u32)> {
        None
    }
    /// Milliseconds of music that must be in hand while the card is written to: less where the memory cannot hold so much
    fn for_writing(&self) -> u32 {
        8000
    }
    /// The name of the song as it is shown
    fn title(&self) -> &str;
    fn lists(&self) -> Option<(&List, &List)>;
    fn uploads(&mut self) -> Vec<Upload>;
    fn groups(&mut self) -> (Vec<(u16, Group)>, Vec<u16>);
    /// What has to outlive a restart, as soon as it is known
    fn kept(&self) -> Option<Kept> {
        None
    }
    /// The page, and of the drawer the one that lies open
    fn place(&self) -> (u32, Option<u8>) {
        (0, None)
    }
}
/// What a console must know when it is switched on: how it was when it went off, or any of these if that was no proper end
#[derive(Clone, Debug)]
pub struct Before {
    pub any: Vec<Kept>,
    pub proper: bool,
    /// Files were thrown away or got other names: one of them can be gone out of the queue that was written before.
    pub edits: bool,
}
impl Before {
    fn queue(&self, was: &Kept, is: &Kept) -> bool {
        let mut rest = was.queue.iter();
        was.queue == is.queue
            || self.edits && is.queue.len() + 1 == was.queue.len() && is.queue.iter().all(|q| rest.any(|r| r == q))
    }
    /// What is missing, if anything is
    fn missing(&self, is: &Kept, since: Ns) -> Option<String> {
        let (last, mark) = (self.any.last()?, |k: &Kept| k.song.map(|s| s.0));
        if self.proper {
            let ms = |k: &Kept| k.song.map_or(0, |s| s.1 as i64);
            let gone = ms(is) - ms(last);
            let part = match () {
                _ if is.settings != last.settings => "settings",
                _ if mark(is) != mark(last) => "the song",
                _ if !(-1500..1500 + (since / MS) as i64).contains(&gone) => "the place in the song",
                _ if is.queue != last.queue => "the queue",
                _ if is.stars != last.stars => "stars",
                _ => return None,
            };
            return Some(format!("{part}: {is:?}\n  instead of {last:?}"));
        }
        let none = |same: &dyn Fn(&Kept) -> bool| !self.any.iter().any(same);
        let part = match () {
            _ if none(&|k| k.settings == is.settings) => "settings",
            _ if none(&|k| mark(k) == mark(is)) => "a song",
            _ if none(&|k| self.queue(k, is)) => "a queue",
            _ if none(&|k| k.stars == is.stars) => "stars",
            _ => return None,
        };
        Some(format!("{part} of no time before the cut: {is:?}\n  last {last:?}"))
    }
}
pub struct Parts {
    pub face: Box<dyn Face>,
    pub feeder: Feeder,
    pub cook: Cook,
    pub voice: Voice,
    pub worker: Option<Worker>,
}
pub type Make = Arc<dyn Fn(Arc<World>, Box<dyn Decoders>, Rate) -> Res<Parts> + Send + Sync>;

#[derive(Clone)]
pub struct Setup {
    pub costs: Costs,
    pub seed: u32,
    pub shelf: Shelf,
    pub rom: Shelf,
    pub plug: bool,
    /// Every song on the card is one of these: the ear can follow, and silence is never right.
    pub tunes: Option<Arc<Tunes>>,
    /// Keep everything that is heard
    pub tape: bool,
    /// Draw pictures
    pub pictures: bool,
    /// Each screen as a file of its own, under the names of `tools/emu`, for its `compare`
    pub apart: bool,
    /// Bytes of ordinary memory, if not those of the console
    pub memory: Option<usize>,
    /// Lines of history
    pub keep: usize,
    /// Folder of this PC for the files of the player whenever the app is left
    pub leave: Option<PathBuf>,
    /// How it was before it was switched off
    pub before: Option<Before>,
    /// A file of the card was damaged before this start. Its small gaps come whenever it is its turn.
    pub damaged: bool,
    pub make: Make,
}

/// What the hands do at this moment
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    pub keys: Keys,
    pub touch: Option<(f32, f32)>,
    pub pad: (f32, f32),
    pub stick: (f32, f32),
    pub tilt: (f32, f32),
    pub ground: Option<[f32; 3]>,
    pub shake: f32,
    pub depth: f32,
}
#[derive(Default)]
struct Out {
    open: bool,
    ready: Ns,
    pieces: VecDeque<[[i16; 2]; cost::PIECE]>,
    /// Voice says that nothing will be heard until somebody wants something.
    resting: bool,
    /// The output has begun to take pieces: since when, and how many
    since: Option<Ns>,
    taken: u64,
}
/// What the main thread last knew
#[derive(Clone, Debug, Default)]
pub struct Shown {
    pub at: Ns,
    pub now: Now,
    pub on: bool,
    pub title: String,
    pub needs: u32,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub frames: u64,
    pub drawn: u64,
    /// Drawn although it looks the same
    pub wasted: u64,
    pub slowest_frame: Ns,
    /// Work of the frame that took most of it, its corners and its orders; and of all lists together
    pub heaviest: (Ns, u64, u64),
    pub drawing: Ns,
    pub slowest_answer: Ns,
    pub slowest_home: Ns,
    pub ending: Ns,
    pub gaps: u64,
    pub songs: u64,
    /// The first picture and the first sound after the start
    pub first_picture: Option<Ns>,
    pub first_sound: Option<Ns>,
    /// The first songs in a list, and since when all titles of the card are there
    pub first_list: Option<Ns>,
    pub all_titles: Option<Ns>,
    /// How many there were then
    pub titles: usize,
    /// While the card is read: the numbers on the screen, since when, and the longest time that they stood still, and its end
    pub reading: Option<((u32, u32), Ns)>,
    pub still: (Ns, Ns),
    /// Requests for memory in one frame: at most, and at most in one that drew nothing
    pub asked: u64,
    pub asked_at_rest: u64,
    /// Seconds
    pub worst_joint: f64,
    pub worst_place: f64,
    pub worst_silence: Ns,
    /// From a wish to have music to hearing it
    pub slowest_sound: Ns,
    pub longest_step: [Ns; crate::sim::SEATS],
}
pub struct Things {
    pub trace: Trace,
    pub tally: Tally,
    pub hands: Hands,
    pub plug: bool,
    /// Closed
    pub lid: bool,
    /// Since when they are so
    pub plug_at: Ns,
    pub lid_at: Ns,
    pub volume: u8,
    pub senses: Senses,
    /// A last sample that jumps away when the pen is lifted
    slip: Option<(f32, f32)>,
    /// Since when something new waits for an answer, and `in_front` at that time
    asked: Option<(Ns, Ns)>,
    /// So long Cook has gone before the screens in all, because music would have broken off
    in_front: Ns,
    /// Cook stands there now, since then
    in_front_since: Option<Ns>,
    events: VecDeque<(Happened, Ns)>,
    pub away: bool,
    pub asleep: bool,
    pub closing: bool,
    pub ended: bool,
    /// A thread gave up: nothing more to learn from this run
    pub dead: bool,
    out: Out,
    /// Faults were ordered, so until then not every silence is wrong
    pub rough: Ns,
    ear: Ear,
    before: Option<Stretch>,
    pub tape: Vec<[i16; 2]>,
    pub shown: Shown,
    /// A write that came too early, unless the next look of the main thread says that it did not
    early: Option<(Ns, Who, String)>,
    /// When the main thread last left the card to those who write
    rich: Ns,
    /// The owner has changed lists or files, now or before the last cut
    pub edits: bool,
    /// The last write that came in time
    wrote: Option<Ns>,
    /// A moment without sound and how long it was, unless the music ends soon: then it was the end of a fade
    hush: Option<(Ns, Ns)>,
    pub shot: Option<PathBuf>,
    wants: Vec<Intent>,
    /// The script has wanted something since the start
    wanted: bool,
    /// The last touch or button, the last thing the console did, and whether music was wanted then
    pub touched: Ns,
    /// When something was still held
    pub held: Ns,
    pub event: Ns,
    /// When the ear could last not be believed
    coloured: Ns,
    /// Nobody can hear this song, though it plays
    deaf: bool,
    /// When a button or a toy was heard last: the globe rings for ten seconds when the song changes
    rung: Ns,
    event_playing: bool,
    /// Playing when HOME came, and the plug at that time
    back_may_play: Option<bool>,
    stays_awake: bool,
    quiet: Option<Ns>,
    told_quiet: bool,
    wrong_place: u32,
    /// The state is `Playing`, and since when it is so or not
    played: bool,
    turned: Ns,
    worker: bool,
    /// Everything that has to outlive a restart, each since when it was so
    pub kept: VecDeque<(Ns, Kept)>,
    /// Compared with the time before the start
    compared: bool,
    /// Pictures drawn in each theme of each page
    pub pages: crate::report::Pages,
    /// Seconds the clock was turned on, and what the battery says
    pub clock: i64,
    pub battery: Option<(u8, bool)>,
    /// What the worker has to do with the bytes it read and wrote in this step
    worker_owes: Ns,
    log: String,
    rng: Rng,
}
pub struct World {
    pub sim: Arc<Sim>,
    pub setup: Setup,
    pub count: &'static Count,
    pub card: Card,
    rom: Card,
    pub out: Rate,
    m: Mutex<Things>,
    voice: Mutex<Option<Voice>>,
    parts: Mutex<(Option<Feeder>, Option<Cook>, Option<Worker>)>,
    share: Mutex<Share>,
    /// Of the worker: odd while it is at a step, another number for each one
    pulse: AtomicU32,
    me: Weak<World>,
}

impl Things {
    pub fn dice(&mut self, n: u32) -> u32 {
        self.rng.below(n)
    }
    /// Counts how long Cook has stood in front up to now.
    fn front(&mut self, now: Ns) {
        if let Some(at) = &mut self.in_front_since {
            self.in_front += now - std::mem::replace(at, now);
        }
    }
    /// The last time that somebody or something may have changed what is heard
    fn stirred(&self) -> Ns {
        self.touched.max(self.held).max(self.event)
    }
    /// Since when nothing is heard
    pub fn quiet_since(&self) -> Option<Ns> {
        self.quiet
    }
}
impl World {
    pub fn new(setup: Setup) -> Arc<World> {
        let costs = setup.costs;
        let sim = Arc::new(Sim::new(costs.cores));
        (0..3).for_each(|c| sim.set_pace(c, costs.pace[0][c]));
        let (card, rom) = Card::new(sim.clone(), costs.card, setup.seed, setup.shelf.clone(), setup.rom.clone());
        // nobody pays for this look at the settings: the app takes it before anything else begins
        let out = if ft_shell::wide(&card) { Rate::CSND } else { Rate::NDSP };
        let w = Arc::new_cyclic(|me: &Weak<World>| World {
            count: Count::new(setup.memory.unwrap_or(0), costs.memory),
            card,
            rom,
            out,
            share: Mutex::new(Share::NEW),
            pulse: AtomicU32::new(0),
            m: Mutex::new(Things {
                trace: Trace::new(setup.keep),
                tally: Tally::default(),
                hands: Hands::default(),
                plug: setup.plug,
                lid: false,
                plug_at: 0,
                lid_at: 0,
                volume: 40,
                senses: Senses::default(),
                slip: None,
                asked: None,
                in_front: 0,
                in_front_since: None,
                events: VecDeque::new(),
                away: false,
                asleep: false,
                closing: false,
                ended: false,
                dead: false,
                out: Out::default(),
                rough: 0,
                ear: Ear::new(setup.tunes.as_ref().map_or(PLAIN, |t| t.way), out),
                before: None,
                tape: vec![],
                shown: Shown::default(),
                early: None,
                rich: 0,
                edits: setup.before.is_some(),
                wrote: None,
                hush: None,
                shot: None,
                wants: vec![],
                wanted: false,
                touched: 0,
                held: 0,
                event: 0,
                coloured: 0,
                deaf: false,
                rung: 0,
                event_playing: true,
                back_may_play: None,
                stays_awake: false,
                quiet: Some(0),
                told_quiet: false,
                wrong_place: 0,
                played: false,
                turned: 0,
                worker: false,
                kept: VecDeque::new(),
                compared: false,
                pages: Default::default(),
                clock: 0,
                battery: None,
                worker_owes: 0,
                log: String::new(),
                rng: Rng::new(setup.seed),
            }),
            voice: Mutex::new(None),
            parts: Mutex::new((None, None, None)),
            me: me.clone(),
            sim: sim.clone(),
            setup,
        });
        let me: Weak<World> = Arc::downgrade(&w);
        sim.set_quick(me.clone());
        w.card.set_watch(me);
        w
    }
    pub fn things(&self) -> MutexGuard<'_, Things> {
        self.m.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn try_things(&self) -> Option<MutexGuard<'_, Things>> {
        self.m.try_lock().ok()
    }
    pub fn say(&self, text: String) {
        let _desk = count_for(None);
        let now = self.sim.now();
        self.things().trace.say(now, me().unwrap_or(Who::Hand), text);
    }
    pub fn broke(&self, law: Law, text: String) {
        let _desk = count_for(None);
        let now = self.sim.now();
        self.things().trace.broke(now, me().unwrap_or(Who::Hand), law, text);
    }
    /// Starts the four threads that may stop in the middle of something; the voice and the output need none.
    pub fn threads(self: &Arc<Self>) -> Vec<std::thread::JoinHandle<()>> {
        type Body = fn(&Arc<World>);
        let all: [(Who, Body); 4] = [
            (Who::Main, main_thread),
            (Who::Feeder, feeder_thread),
            (Who::Cook, cook_thread),
            (Who::Worker, worker_thread),
        ];
        all.map(|(who, body)| {
            let w = self.clone();
            // real stacks are small, but what counts them is the ARM build
            let t = std::thread::Builder::new().stack_size(8 << 20);
            t.spawn(move || {
                w.sim.enter(who);
                run(&w, || body(&w));
                w.sim.leave();
            })
            .unwrap_or_else(|e| panic!("no thread: {e}"))
        })
        .into()
    }

    /// Something the console tells the player
    pub fn event(&self, h: Happened) {
        let now = self.sim.now();
        let mut g = self.things();
        let t = &mut *g;
        t.trace.say(now, Who::Hand, format!("{h:?}"));
        match h {
            // the first thing it learns when it comes to itself; what else has happened it finds out after that. After HOME it
            // looks at the plug first (`Told::Back` in `app/src/life.rs`)
            Happened::Awake => t.events.push_front((h, now)),
            _ => t.events.push_back((h, now)),
        }
        t.event = now;
        t.event_playing = t.shown.on;
        match h {
            Happened::Away => {
                // a tap just before it was obeyed, but no screen has said so yet
                let tapped = now < t.touched.max(t.held) + 100 * MS;
                // a plug counts as in after a second (`PLUG_MS` in crates/play)
                let plug = t.plug && now > t.plug_at + SEC;
                // a recording makes the music wait, and HOME ends it
                t.back_may_play = (t.shown.on || tapped || t.senses.ear).then_some(plug);
            }
            Happened::Back => {
                t.event_playing = t.back_may_play.take() == Some(t.plug);
            }
            _ => {}
        }
        drop(g);
        self.sim.wake(Who::Main);
    }
    /// The hands do something else now.
    pub fn hands(&self, f: impl FnOnce(&mut Hands)) {
        let now = self.sim.now();
        let mut g = self.things();
        let t = &mut *g;
        let was = t.hands;
        f(&mut t.hands);
        if t.hands == was {
            return;
        }
        if let (Some(p), None) = (was.touch, t.hands.touch) {
            if t.rng.below(3) == 0 {
                t.slip = Some((p.0 + t.rng.range(-40.0, 40.0), p.1 + t.rng.range(-40.0, 40.0)));
            }
        }
        if !(t.asleep || t.away) {
            if t.asked.is_none() {
                t.front(now);
                t.asked = Some((now, t.in_front));
            }
            t.touched = now;
        }
        drop(g);
        self.sim.wake(Who::Main);
    }

    /// Somebody has chosen something on the screens.
    pub fn want(&self, i: Intent) {
        let now = self.sim.now();
        let mut t = self.things();
        t.wants.push(i);
        t.wanted = true;
        t.touched = now;
        drop(t);
        self.sim.wake(Who::Main);
    }

    fn open_output(&self) {
        let now = self.sim.now();
        self.things().out = Out { open: true, ready: now + cost::OPEN, ..Default::default() };
        self.sim.begin(Who::Output);
        self.sim.begin(Who::Voice);
    }
    fn close_output(&self) {
        let now = self.sim.now();
        let mut t = self.things();
        t.out = Out::default();
        t.quiet.get_or_insert(now);
    }

    /// A piece of sound has reached the ear.
    fn heard(&self, t: &mut Things, now: Ns, p: &[[i16; 2]]) {
        if self.setup.tape {
            t.tape.extend_from_slice(p);
        }
        let loud = p.iter().flatten().any(|v| v.unsigned_abs() > 8);
        let lid = if t.shown.now.state == State::Playing { LID_GRACE } else { CLICK_GRACE };
        if loud && t.lid && !t.plug && now > (t.lid_at + lid).max(t.plug_at + PLUG_GRACE) {
            t.trace.broke(now, Who::Output, Law::Speaker, "the lid is closed and nothing is plugged in".into());
        }
        if !loud {
            t.quiet.get_or_insert(now);
        } else if let Some(from) = t.quiet.take() {
            t.told_quiet = false;
            t.tally.first_sound.get_or_insert(now);
            let gone = now - from;
            let wished = t.stirred();
            // a paused song leaves the sounds of the pages, and these come when they like
            let plays = t.shown.now.state == State::Playing;
            // the end of a song that was cut off cannot be made into sound
            let torn = self.setup.damaged && gone < 100 * MS;
            if self.setup.tunes.is_some()
                && plays
                && !torn
                && !t.deaf
                && t.rough <= now
                && from > 0
                && wished + 2 * SEC < from
            {
                t.hush.get_or_insert((now, gone));
            }
            // the clicks of the buttons are no music
            if t.touched > from && t.shown.now.state != State::Paused {
                t.tally.slowest_sound = t.tally.slowest_sound.max(now - t.touched);
            }
        }
        let Some(tunes) = &self.setup.tunes else { return };
        t.ear.hear(p);
        for b in std::mem::take(&mut t.ear.done) {
            t.before = Some(b);
        }
        // a new stretch is known after some pieces: then its joint to the one before can be measured
        if let (Some(a), Some(b)) = (t.before, t.ear.now) {
            if b.to - b.from < 8 * cost::PIECE as u64 {
                return;
            }
            t.before = None;
            t.tally.songs += 1;
            let since = self.out.ms(b.to - a.to) * MS;
            if t.rough > now
                || t.stirred().max(t.rung) + SEC + since > now
                || t.coloured + 10 * SEC > now && t.coloured > 0
            {
                return;
            }
            let off = tunes.joint(&a, &b, self.out);
            t.tally.worst_joint = t.tally.worst_joint.max(off.abs());
            // both ends are measured
            if off.abs() > tunes.way.off(a.voice) + tunes.way.off(b.voice) {
                let text = format!("{:+.3} ms between song {} and {}", off * 1000.0, a.voice, b.voice);
                t.trace.broke(now, Who::Output, Law::Joint, text);
            }
        }
    }
    /// Compares what the screens say with the ear.
    /// Nothing may be listening or looking now.
    fn check_senses(&self, when: &str) {
        let s = self.things().senses.clone();
        if s.ear || s.eye != ft_view::model::Eye::Off {
            self.broke(Law::Home, format!("{when}: microphone {}, camera {:?}", s.ear, s.eye));
        }
    }
    fn check_place(&self, t: &mut Things, now: Ns) {
        let playing = t.shown.now.state == State::Playing;
        // a finger is gone when it has been away for a moment: a tap just before HOME counts after it
        if playing && !t.played && t.event > t.touched.max(t.held) + 100 * MS && !t.event_playing {
            let text = format!("{} after the console did something", time(now - t.event));
            t.trace.broke(now, Who::Main, Law::ByItself, text);
        }
        if playing != t.played {
            t.trace.say(now, Who::Main, format!("{:?}", t.shown.now.state));
            (t.played, t.turned) = (playing, now);
        }
        let over = |gone: Ns| if gone < 100 * MS { 4 * SEC } else { 0 };
        if !playing {
            t.hush = None;
        } else if let Some((at, gone)) = t.hush.take_if(|h| h.0 + over(h.1) <= now) {
            t.tally.worst_silence = t.tally.worst_silence.max(gone);
            t.trace.broke(at, Who::Output, Law::Silence, format!("nothing to hear for {} ms", gone / MS));
        }
        let s = &t.shown;
        let calm = t.stirred() + 6 * SEC < now && t.rough <= now && !t.deaf;
        if let (true, true, Some(from), false) = (playing, calm && self.setup.tunes.is_some(), t.quiet, t.told_quiet) {
            if now - from > 3 * SEC {
                t.told_quiet = true;
                t.trace.broke(now, Who::Main, Law::Silence, "it should play, and nothing is heard".into());
            }
        }
        let ear = t.ear.place().filter(|_| t.quiet.is_none());
        if !playing && ear.is_some() && t.turned.max(t.stirred()) + SEC < now {
            t.turned = now;
            t.trace.broke(now, Who::Main, Law::Place, format!("music is heard, and it is {:?}", s.now.state));
        }
        let ear = ear.filter(|_| playing && t.rung + SEC < now && (t.coloured == 0 || t.coloured + 10 * SEC < now));
        let (Some(tunes), Some((voice, at, turn))) = (&self.setup.tunes, ear) else {
            t.wrong_place = 0;
            return;
        };
        let off = s.now.ms as f64 / 1000.0 - at;
        let off = off - (off / turn).round() * turn;
        let other = made::number(&s.title).is_some_and(|n| tunes.voice(n) != voice);
        // An Ogg whose first pages are broken begins with its first whole page, like one that was cut out of a longer one: when
        // files were damaged, only another song is wrong.
        let near = off.abs() < 0.06 + tunes.way.off(voice);
        if (near || t.rough == Ns::MAX) && !other {
            if near {
                t.tally.worst_place = t.tally.worst_place.max(off.abs());
            }
            t.wrong_place = 0;
            return;
        }
        t.wrong_place += 1;
        let most = match () {
            // with a card that gives no song one follows the other so quickly that no eye could tell
            _ if t.rough > now => 60,
            // where a song ends with a whole turn, the next one is only known by going faster or slower
            _ if other && s.now.ms < 1500 && !tunes.way.exact => 90,
            _ => 5,
        };
        if t.wrong_place == most {
            let text = format!("shown: {} at {} ms, heard: {voice}, {:.0} ms away", s.title, s.now.ms, off * 1000.0);
            t.trace.broke(now, Who::Main, Law::Place, text);
        }
    }
    /// The hands as the console reads them: noisy, sometimes with nothing at all in between
    fn sample(&self, t: &mut Things) -> Hands {
        let mut h = t.hands;
        if let Some(p) = &mut h.touch {
            p.0 = (p.0 + t.rng.below(3) as f32 - 1.0).round().clamp(0.0, 319.0);
            p.1 = (p.1 + t.rng.below(3) as f32 - 1.0).round().clamp(0.0, 239.0);
            if t.rng.below(50) == 0 {
                h.touch = None;
            }
        } else if let Some(p) = t.slip.take() {
            h.touch = Some((p.0.clamp(0.0, 319.0).round(), p.1.clamp(0.0, 239.0).round()));
        }
        h
    }
    /// Remembers what a restart must not lose, and compares it with the time before this start.
    fn keep(&self, face: &dyn Face) {
        let _desk = count_for(None);
        let Some(k) = face.kept() else { return };
        let (page, now) = (face.place(), self.sim.now());
        let mut g = self.things();
        let t = &mut *g;
        *t.pages.entry((k.settings[0], page.0, page.1)).or_default() += 1;
        if !std::mem::replace(&mut t.compared, true) && t.touched == 0 && !t.wanted {
            if let Some(text) = self.setup.before.as_ref().and_then(|b| b.missing(&k, now)) {
                t.trace.broke(now, Who::Main, Law::Lost, text);
            }
        }
        match t.kept.back_mut() {
            // only the place in the song goes on
            Some((_, last)) if last.song.map(|s| s.0) == k.song.map(|s| s.0) => {
                last.song = k.song;
                if *last != k {
                    t.kept.push_back((now, k));
                }
            }
            _ => t.kept.push_back((now, k)),
        }
        // the last ones in two and a half minutes, and the one that was true when they began
        while t.kept.get(1).is_some_and(|k| k.0 + 150 * SEC < now) {
            t.kept.pop_front();
        }
    }
    fn next_event(&self) -> Option<(Happened, Ns)> {
        self.things().events.pop_front()
    }
    fn wait_event(&self, which: fn(Happened) -> bool) {
        while !self.things().events.iter().any(|e| which(e.0)) {
            self.sim.sleep(LONG);
        }
    }
}

thread_local! { static LAST: RefCell<String> = const { RefCell::new(String::new()) }; }
/// Runs the code of the player; if it gives up the run is over and the reason is kept.
fn run(w: &World, f: impl FnOnce()) {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |i| match me() {
            None | Some(Who::Hand) => before(i),
            _ => {
                let _desk = count_for(None);
                let at = std::backtrace::Backtrace::force_capture().to_string();
                let ours = at.lines().filter(|l| l.contains("/crates/") || l.contains("/codec/rs"));
                let ours: Vec<_> = ours.map(str::trim).take(6).collect();
                LAST.set(format!("{} {}", i.to_string().replace('\n', " "), ours.join(" ")));
            }
        }));
    });
    let r = {
        let _player = count_for(Some(w.count));
        catch_unwind(AssertUnwindSafe(f))
    };
    if let Err(e) = r {
        if !e.is::<Off>() {
            w.broke(Law::Panic, LAST.take());
            w.things().dead = true;
            w.sim.wake(Who::Hand);
        }
    }
}

/// Repeats the steps of a part until the app ends.
fn steps(w: &World, mut step: impl FnMut() -> (Step, Ns)) {
    let works = me() == Some(Who::Worker);
    let mut pulse = 1;
    while !w.things().closing {
        let from = w.sim.now();
        if works {
            pulse += 2;
            w.pulse.store(pulse, Relaxed);
        }
        let (s, cost) = step();
        w.sim.spend(cost);
        let took = w.sim.now() - from;
        if let Some(who) = me() {
            let mut t = w.things();
            let l = &mut t.tally.longest_step[who as usize];
            *l = took.max(*l);
        }
        if let Step::Wait(ms) = s {
            if works {
                w.pulse.store(0, Relaxed);
            }
            w.sim.sleep(if ms == u32::MAX { LONG } else { ms as Ns * MS });
        }
    }
}
fn feeder_thread(w: &Arc<World>) {
    let Some(mut p) = w.parts().0.take() else { return };
    steps(w, || (marks::step(Who::Feeder, || p.step()), cost::FEED));
}
/// `IN_FRONT` of app/src/crew.rs
const IN_FRONT: Ns = 250 * MS;
fn cook_thread(w: &Arc<World>) {
    let Some(mut p) = w.parts().1.take() else { return };
    let mut since = 0;
    steps(w, || {
        let s = marks::step(Who::Cook, || p.step());
        let front = w.cook_goes(p.hurry());
        let now = w.sim.now();
        if !front {
            since = now;
        } else {
            // as in app/src/crew.rs: now and then the others get their turn all the same
            if now - since > IN_FRONT {
                w.cook_goes(0);
                w.sim.sleep(0);
                w.cook_goes(255);
                since = now;
            }
        }
        (s, cost::COOK)
    });
}
fn worker_thread(w: &Arc<World>) {
    let Some(mut p) = w.parts().2.take() else { return };
    steps(w, || {
        let s = marks::step(Who::Worker, || p.step());
        (s, cost::WORK + std::mem::take(&mut w.things().worker_owes))
    });
    w.parts().2 = Some(p);
    w.sim.wake(Who::Main);
}
impl World {
    /// Below the screens as long as there is time. True: before them. The voice decides that, too, in the middle of its steps.
    fn cook_goes(&self, hurry: u8) -> bool {
        let front = hurry > 128;
        self.sim.set_rank(Who::Cook, if front { 5 } else { 2 });
        let now = self.sim.now();
        let mut t = self.things();
        t.front(now);
        t.in_front_since = front.then_some(now);
        front
    }
    /// As in app/src/crew.rs
    fn share(&self) {
        let mut s = self.share.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ahead) = s.look((self.sim.now() / MS) as u32, self.pulse.load(Relaxed), self.main_worked()) {
            self.sim.set_rank(Who::Worker, if ahead { 3 } else { 1 });
        }
    }
    /// The main thread, as `Share` counts it. On the New ones the worker has another core.
    fn main_worked(&self) -> u32 {
        let work = if self.setup.costs.new { 0 } else { self.sim.used().0[Who::Main as usize].work };
        (work as u128 * Share::PART as u128 / MS as u128) as u32
    }
    fn owes(&self) -> bool {
        let mut s = self.share.lock().unwrap_or_else(|e| e.into_inner());
        let owes =
            !self.setup.costs.new && s.owes((self.sim.now() / MS) as u32, self.pulse.load(Relaxed), self.main_worked());
        if owes {
            self.sim.set_rank(Who::Worker, 3);
        }
        owes
    }
    fn parts(&self) -> MutexGuard<'_, (Option<Feeder>, Option<Cook>, Option<Worker>)> {
        self.parts.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Parts of the player that nobody took hold the world, and the world holds them.
    pub fn empty(&self) {
        let parts = std::mem::take(&mut *self.parts());
        let voice = self.voice.lock().unwrap_or_else(|e| e.into_inner()).take();
        drop((parts, voice));
    }
}

fn main_thread(w: &Arc<World>) {
    let decoders = Box::new(Slowed { inner: ft_codec::Libs, sim: w.sim.clone(), out: w.out, count: w.count });
    let mut face = match (w.setup.make)(w.clone(), decoders, w.out) {
        Ok(p) => {
            *w.voice.lock().unwrap_or_else(|e| e.into_inner()) = Some(p.voice);
            let worker = p.worker.is_some();
            w.things().worker = worker;
            *w.parts() = (Some(p.feeder), Some(p.cook), p.worker);
            for (who, there) in [(Who::Feeder, true), (Who::Cook, true), (Who::Worker, worker)] {
                if there {
                    w.sim.begin(who);
                }
            }
            p.face
        }
        Err(e) => panic!("does not start: {e}"),
    };
    w.say("ready".into());
    // nobody can be answered before that
    {
        let (mut t, now) = (w.things(), w.sim.now());
        t.asked = None;
        t.events.iter_mut().for_each(|e| e.1 = now);
    }
    w.open_output();
    let mut chip = w.setup.pictures.then(ft_soft::Chip::new);
    #[cfg(feature = "chip")]
    let mut console = ft_chip::Console::open();
    // what lies on the screens: nothing at the start, something of the HOME menu after that
    let nothing = [look(&List::default()); 2];
    let mut looks = nothing;
    let (mut last, mut wasted) = (w.sim.awake(), 0);
    let mut may_sleep_since = None;
    // since when somebody waits for the first picture
    let mut seen = 0;
    loop {
        while let Some((h, at)) = w.next_event() {
            let from = w.sim.now();
            face.happened(h);
            {
                let (now, on) = (face.now(), face.playing());
                let mut t = w.things();
                (t.shown.at, t.shown.now, t.shown.on) = (from, now, on);
            }
            w.sim.spend(cost::FRAME);
            let now = w.sim.now();
            let took = now - at;
            {
                let mut t = w.things();
                if h == Happened::Away {
                    t.tally.slowest_home = t.tally.slowest_home.max(took);
                }
            }
            if h == Happened::Away && took > 50 * MS {
                w.broke(Law::Home, format!("{} ms, {} of them in `happened`", took / MS, (now - from) / MS));
            }
            match h {
                Happened::Away => {
                    w.close_output();
                    // what was touched in the same moment waits until the owner is back
                    (w.things().away, w.things().asked) = (true, None);
                    w.check_senses("HOME");
                    w.sim.wake(Who::Hand);
                    w.wait_event(|h| matches!(h, Happened::Back | Happened::Closing));
                    let mut t = w.things();
                    // a finger from before is not answered any more
                    (t.away, t.asked) = (false, None);
                }
                Happened::Back | Happened::Awake => {
                    w.open_output();
                    // before the first picture there is nothing to draw again
                    if looks != nothing {
                        looks = [0; 2];
                    }
                    last = w.sim.awake();
                    seen = w.sim.now();
                }
                Happened::Closing => {
                    w.keep(&*face);
                    drop(face);
                    return close(w, at);
                }
                _ => {}
            }
        }

        w.share();
        if w.owes() {
            w.sim.sleep(Share::TURN as Ns * MS);
        }
        let wants = std::mem::take(&mut w.things().wants);
        for i in wants {
            face.wants(i);
        }
        let from = w.sim.now();
        let (hands, asked) = {
            let mut t = w.things();
            (w.sample(&mut t), t.asked.take())
        };
        let awake = w.sim.awake();
        let input = Input {
            now: awake / MS,
            dt: (awake / MS - last / MS) as u32,
            keys: hands.keys,
            touch: hands.touch,
            pad: hands.pad,
            stick: hands.stick,
            tilt: hands.tilt,
            ground: hands.ground.unwrap_or(Input::DOWN),
            shake: hands.shake * ((awake / MS % 1000) as f32 * 0.004 * std::f32::consts::TAU).sin().abs(),
            depth: hands.depth,
        };
        last = awake;
        let before = w.count.read().asked;
        let wishes = marks::step(Who::Main, || face.frame(&input));
        let memory = w.count.read();
        let now = face.now();
        let fresh = [wishes.draw.top, wishes.draw.bottom];
        let desk = count_for(None);
        // the other threads may run as soon as this one draws
        let (on, title) = (face.playing(), String::from(face.title()));
        {
            let mut t = w.things();
            t.shown = Shown { at: from, now, on, title, needs: face.for_writing().min(8000) };
            // the tape and the disc in the drawer go to another place by themselves when they come to rest
            let moved = now.state == State::Loading && face.place().1.is_some();
            if !face.as_recorded() || moved {
                t.coloured = from;
            }
            t.deaf = face.as_radio() && w.setup.tunes.as_ref().is_some_and(|s| s.way.exact);
            let (songs, whole) = face.listed();
            if songs > 0 {
                t.tally.first_list.get_or_insert(from);
            }
            // not since the last look at the card: somebody may ask for a new one that finds the same
            if whole && songs > t.tally.titles {
                (t.tally.titles, t.tally.all_titles) = (songs, Some(from));
            }
            let was = t.tally.reading;
            if let Some((_, since)) = was {
                t.tally.still = t.tally.still.max((from - since, from));
            }
            t.tally.reading = face.reading().map(|n| was.filter(|w| w.0 == n).unwrap_or((n, from)));
        }
        w.keep(&*face);
        // what was drawn, and what it costs
        let mut cost = cost::FRAME;
        let uploads = face.uploads();
        let (groups, gone) = face.groups();
        let mut new = !uploads.is_empty() || !groups.is_empty();
        if let Some(c) = &mut chip {
            gone.iter().for_each(|&g| c.unload(g));
            groups.iter().for_each(|(n, g)| c.load(*n, g));
            uploads.iter().for_each(|u| c.upload(u));
        }
        let still = looks;
        // corners and orders of what is drawn
        let mut size = (0, 0);
        if fresh != [false; 2] {
            cost += cost::DRAWN;
        }
        if let Some((top, bottom)) = face.lists() {
            for (i, l) in [top, bottom].into_iter().enumerate() {
                looks[i] = look(l);
                if fresh[i] {
                    let eye = if i == 0 && wishes.depth > 0.0 { cost::OTHER_EYE } else { 0 };
                    let (corners, orders) = (l.verts.len() as u64, l.cmds.len() as u64);
                    cost += corners * cost::CORNER + orders * (cost::ORDER + eye);
                    size.0 += corners;
                    size.1 += orders;
                    new |= looks[i] != still[i];
                } else if looks[i] != still[i] && wishes.lights {
                    looks[i] = still[i];
                    w.broke(Law::Drawn, format!("the {} screen has changed and is not drawn", ["upper", "lower"][i]));
                }
            }
            let shot = w.things().shot.take();
            if let (Some(c), Some(path)) = (&chip, shot) {
                let [left, right] = c.eyes(top, 400, 240, wishes.depth);
                let low = c.draw(bottom, 320, 240, 0.0);
                if w.setup.apart {
                    let name = path.file_stem().unwrap_or_default().to_string_lossy();
                    let save =
                        |i: &ft_soft::Image, part| i.save_png(&path.with_file_name(format!("{name}-{part}.png")));
                    let right = (wishes.depth > 0.0).then_some(&right);
                    _ = (save(&left, "top"), save(&low, "bottom"), right.map(|i| save(i, "right")));
                } else {
                    let both = ft_soft::Image::beside(&[left, right], 8);
                    _ = ft_soft::Image::below(&[both, low], 4).save_png(&path);
                }
                w.sim.wake(Who::Hand);
            }
        }
        let (page, toy) = face.place();
        marks::note(|| {
            format!(
                "frame {} {} {} {} {} {} {page} {}",
                awake / MS,
                fresh[0] as u8,
                fresh[1] as u8,
                size.0,
                size.1,
                wishes.rest,
                toy.unwrap_or(u8::MAX)
            )
        });
        #[cfg(feature = "chip")]
        {
            console.groups(groups, gone);
            console.uploads(uploads);
            if let Some((top, bottom)) = face.lists() {
                // now and then as if somebody had pushed the slider: every page is drawn for one eye and for two
                let depth = if awake / MS % 512 < 64 { 1.0 - wishes.depth } else { wishes.depth };
                console.frame(&format!("{} ms", awake / MS), top, bottom, wishes.draw, depth);
            }
            console.news().into_iter().for_each(|n| w.broke(Law::Chip, n));
        }
        #[cfg(not(feature = "chip"))]
        drop((uploads, groups));
        drop(desk);
        let pace = w.setup.costs.pace[(w.setup.costs.new && wishes.fast) as usize];
        (0..3).for_each(|c| w.sim.set_pace(c, pace[c]));
        w.sim.spend(cost);

        let end = w.sim.now();
        let any = fresh != [false; 2];
        // under a finger that lies still, everything may be ready to move
        let still = hands == Hands { depth: hands.depth, tilt: hands.tilt, ground: hands.ground, ..Default::default() };
        wasted = if any && !new && still { wasted + 1 } else { 0 };
        // a few cost nobody anything: news of something that is not in sight, a list that slows down by less than a point, or a
        // thing of the drawer that lies still and waits for up to four seconds before it believes that (the water of the globe)
        if wasted == if toy.is_some() { 240 } else { 120 } {
            let screens =
                ["", "upper screen", "lower screen", "both screens"][fresh[0] as usize + 2 * fresh[1] as usize];
            let theme = face.kept().map_or(0, |k| k.settings[0]);
            let place = format!("{screens}, page {page}, thing {toy:?}, theme {theme}");
            w.broke(Law::Drawn, format!("{wasted} times in a row, and nothing had changed: {place}"));
        }
        let limit = w.setup.costs.memory;
        if memory.most > limit {
            w.broke(Law::Memory, format!("{} KB of {}", memory.most >> 10, limit >> 10));
        }
        let mut g = w.things();
        let t = &mut *g;
        // the main thread may have been about to say that the music is over or that much of it is ready again
        let little = t.shown.on && now.state != State::Empty && now.safe_ms + 500 < 8000;
        if !little {
            t.rich = w.sim.now();
        }
        if let Some((at, who, text)) = t.early.take().filter(|_| little) {
            t.trace.broke(at, who, Law::Early, text);
        }
        let y = &mut t.tally;
        y.frames += 1;
        y.wasted += (any && !new) as u64;
        y.slowest_frame = y.slowest_frame.max(end - from);
        y.drawing += cost - cost::FRAME;
        if cost > y.heaviest.0 {
            y.heaviest = (cost, size.0, size.1);
        }
        y.asked = y.asked.max(memory.asked - before);
        if any {
            y.drawn += 1;
            if y.first_picture.is_none() {
                let took = end - seen;
                y.first_picture = Some(took);
                // a card that stands still at the very first question is waited for: what is seen depends on the settings. Who
                // goes to another page or theme before there is a picture waits for those of that one
                let most = 2 + 2 * (t.touched > 0) as u64;
                let most = if t.rough > end { 10 * SEC } else { most * SEC + w.card.traffic().longest };
                if took > most {
                    t.trace.broke(end, Who::Main, Law::Late, format!("the first picture after {} ms", took / MS));
                }
            }
        } else {
            y.asked_at_rest = y.asked_at_rest.max(memory.asked - before);
        }
        if let Some((at, before)) = asked {
            y.slowest_answer = y.slowest_answer.max(end - at);
            // Music that would break off goes before an answer, and not for longer than a quarter of a second.
            if end - at > 50 * MS + (t.in_front - before).min(IN_FRONT) {
                t.trace.broke(end, Who::Main, Law::Late, format!("{} ms for an answer", (end - at) / MS));
            }
        }
        w.check_place(t, end);

        // the lid: the console sleeps a moment after it may
        let (playing, closed) = (now.state == State::Playing, t.lid);
        may_sleep_since = if closed && wishes.may_sleep { may_sleep_since.or(Some(end)) } else { None };
        let sleeps = may_sleep_since.is_some_and(|s| end - s >= 300 * MS) && t.events.is_empty();
        let calm = end - t.lid_at.max(t.plug_at).max(t.touched) > 6 * SEC;
        // a clock that is set has to stay awake
        let stays = closed && !wishes.may_sleep && !playing && calm && t.rough <= end;
        if stays && !std::mem::replace(&mut t.stays_awake, stays) {
            t.trace.broke(end, Who::Main, Law::Sleep, "lid closed, nothing plays, and it may not sleep".into());
        }
        // what the hands do, not what was read: the console looks again after a reading with nothing in it
        let held = t.hands
            != Hands { depth: t.hands.depth, tilt: t.hands.tilt, ground: t.hands.ground, ..Default::default() }
            || t.slip.is_some();
        if held {
            t.held = end;
        }
        let (plug, shut) = (t.plug, t.lid && end - t.lid_at > LID_GRACE);
        drop(g);
        if shut {
            w.check_senses("the lid");
        }
        if sleeps {
            if playing && plug {
                w.broke(Law::Sleep, "the console sleeps although music plays through headphones".into());
            }
            face.happened(Happened::Asleep);
            w.sim.spend(cost::FRAME);
            w.close_output();
            may_sleep_since = None;
            {
                let mut t = w.things();
                (t.shown.now, t.shown.on, t.asked) = (face.now(), face.playing(), None);
                t.asleep = t.lid;
                if !t.lid {
                    // opened while it fell asleep: the console looks at the lid itself and is awake again at once
                    let now = w.sim.now();
                    t.events.push_back((Happened::Awake, now));
                }
            }
            w.check_senses("sleep");
            w.say("sleeps".into());
            w.sim.wake(Who::Hand);
            w.wait_event(|h| matches!(h, Happened::Awake | Happened::Closing));
        } else if held || wishes.rest == 0 {
            // the next picture
            let next = (w.sim.now() / PICTURE + 1) * PICTURE;
            w.sim.wait_until(next);
        } else {
            let most = if may_sleep_since.is_some() { 100 } else { wishes.rest };
            w.sim.sleep(if most == u32::MAX { LONG } else { most as Ns * MS });
        }
    }
}
/// The app ends: the threads first, then the worker writes what has to be on the card.
fn close(w: &World, at: Ns) {
    w.close_output();
    w.things().closing = true;
    let worker = w.things().worker;
    for t in [Who::Feeder, Who::Cook, Who::Worker] {
        w.sim.wake(t);
    }
    if worker {
        while w.parts().2.is_none() {
            w.sim.sleep(LONG);
        }
        let mut p = w.parts().2.take();
        p.iter_mut().for_each(Worker::finish);
    }
    let mut t = w.things();
    t.tally.ending = w.sim.now() - at;
    t.ended = true;
    drop(t);
    w.sim.wake(Who::Hand);
}
/// A number for everything a list shows
fn look(l: &List) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut mix = |v: u64| h = (h ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(23);
    for v in &l.verts {
        mix(v.x as u16 as u64 | (v.y as u16 as u64) << 16 | (v.z as u16 as u64) << 32);
        mix(v.u as u16 as u64 | (v.v as u16 as u64) << 16 | (u32::from_le_bytes(v.rgba) as u64) << 32);
    }
    let (a, b) = (|t: ft_draw::Tex| t.0 as u64, |f: f32| f.to_bits() as u64);
    for c in &l.cmds {
        match *c {
            Cmd::Tris { tex, blend, first, count } => {
                mix(1 | a(tex) << 8 | (blend as u64) << 24);
                mix(first as u64 | (count as u64) << 32);
            }
            Cmd::Clip(r) => {
                let r = r.unwrap_or_default();
                mix(2 | b(r.x) << 8);
                mix(b(r.y) | b(r.w) << 32);
                mix(b(r.h));
            }
            Cmd::Camera(n) => mix(3 | (n as u64) << 8),
            Cmd::Mesh { mesh, part, tex, look, at, tint } => {
                mix(4 | (part as u64) << 8 | a(mesh) << 16 | a(tex) << 32 | (look as u64) << 48);
                mix(at as u64 | (u32::from_le_bytes(tint) as u64) << 32);
            }
        }
    }
    let solid = format!("{:?}{:?}{:?}{:?}", l.ground, l.cameras, l.looks, l.mats);
    solid.bytes().for_each(|b| mix(b as u64));
    h
}

impl Quick for World {
    fn quick(&self, who: Who) -> (Ns, Ns) {
        let _desk = count_for(None);
        let now = self.sim.now();
        if who == Who::Output {
            return (0, self.output(now));
        }
        let late = {
            let t = self.things();
            if !t.out.open || now < t.out.ready || t.out.pieces.len() >= HOLD {
                return (0, LONG);
            }
            t.out.pieces.len() * cost::PIECE
        };
        let mut piece = [[0; 2]; cost::PIECE];
        let mut voice = self.voice.lock().unwrap_or_else(|e| e.into_inner());
        let Some(v) = &mut *voice else { return (0, LONG) };
        let before = self.count.read().asked;
        let mut on = false;
        run(self, || {
            v.late(late as u32);
            on = marks::step(Who::Voice, || v.fill(&mut piece));
        });
        // a Cook that does not get its turn cannot ask
        self.cook_goes(v.hurry());
        self.share();
        let rings = v.rings();
        if self.count.read().asked != before {
            self.broke(Law::VoiceMemory, format!("{} times in one piece", self.count.read().asked - before));
        }
        let mut t = self.things();
        t.out.resting = !on;
        if rings {
            t.rung = now;
        }
        t.out.pieces.push_back(piece);
        if t.out.since.is_none() {
            self.sim.wake(Who::Output);
        }
        (cost::FILL, if on && t.out.pieces.len() < HOLD { 0 } else { LONG })
    }
}
impl World {
    /// The output takes its next piece. Returns how long until the one after.
    fn output(&self, now: Ns) -> Ns {
        let mut g = self.things();
        let t = &mut *g;
        if !t.out.open {
            return LONG;
        }
        if now < t.out.ready {
            return t.out.ready - now;
        }
        let Some(since) = t.out.since.or((!t.out.pieces.is_empty()).then_some(now)) else {
            self.sim.wake(Who::Voice);
            return LONG;
        };
        if t.out.since.is_none() {
            t.out.taken = 0;
        }
        t.out.since = Some(since);
        match t.out.pieces.pop_front() {
            Some(p) => self.heard(t, now, &p),
            None if t.out.resting => {
                t.out.since = None;
                t.quiet.get_or_insert(now);
                return LONG;
            }
            None => {
                t.tally.gaps += 1;
                let mut text = String::from("no piece for the output;");
                let (used, ..) = self.sim.used();
                for w in crate::sim::THREADS {
                    text += &format!(" {} waited {} ms", crate::trace::who(w), used[w as usize].waited / MS);
                }
                t.trace.broke(now, Who::Output, Law::Gap, text);
                self.heard(t, now, &[[0; 2]; cost::PIECE]);
            }
        }
        t.out.taken += 1;
        self.sim.wake(Who::Voice);
        let frames = t.out.taken as u128 * cost::PIECE as u128;
        let due = since + (frames * SEC as u128 * self.out.den as u128 / self.out.num as u128) as Ns;
        due.saturating_sub(now)
    }
}
impl Watch for World {
    fn card(&self, what: What, path: &str, bytes: usize) {
        let who = me().unwrap_or(Who::Hand);
        let now = self.sim.now();
        let mut g = self.things();
        let t = &mut *g;
        if !matches!(what, What::Read | What::Ends) {
            t.trace.say(now, who, format!("{what:?} {path} {bytes}"));
        }
        if who == Who::Worker {
            t.worker_owes += bytes as u64 * cost::work(path, bytes, what == What::Ends);
        }
        if who == Who::Main && t.shown.at > 0 && !t.closing {
            t.trace.broke(now, who, Law::MainCard, format!("{what:?} {path}"));
        }
        if !matches!(what, What::Write | What::Change) {
            return;
        }
        let low = path.to_ascii_lowercase();
        if low != "/3ds" && low != "/3ds/fliptune" && !low.starts_with("/3ds/fliptune/") {
            // a song gets another place or name, a list from elsewhere another file
            let list = t.edits && (what == What::Change || low.ends_with(".m3u8.new"));
            // the page that times the words of a song keeps them beside it, and what was there before as `.bak`
            let words = what == What::Change
                && (low.ends_with(".lrc") || low.ends_with(".lrc.bak"))
                && t.pages.keys().any(|k| k.2 == Some(ft_table::page::WORDS));
            let asked = list || words;
            if !asked {
                t.trace.broke(now, who, Law::Owner, path.into());
            }
        }
        // what was in hand when the main thread looked last, less the time since
        let gone = (now - t.shown.at) / MS;
        let safe = t.shown.now.safe_ms as u64;
        let wants = t.shown.on && matches!(t.shown.now.state, State::Playing | State::Loading);
        let little = wants && safe + 500 < t.shown.needs as u64 + gone && !t.closing && !t.away;
        // what was begun in time is finished, also when somebody goes to another song meanwhile; and between the last look
        // whether it may be done and the first byte the card takes its time
        if !little || t.rich + 50 * MS > now {
            t.wrote = Some(now);
        } else if t.early.is_none() && t.wrote.is_none_or(|w| w + 1500 * MS < now) {
            t.early = Some((now, who, format!("{path} with {safe} ms in hand {gone} ms ago")));
        }
    }
    fn card_done(&self, what: What, took: Ns) {
        if took > 100 * MS && me() == Some(Who::Worker) {
            // the card stood still in the middle of a change: that time does not count for what still belongs to it
            let (now, mut t) = (self.sim.now(), self.things());
            t.wrote = t.wrote.map(|w| if w + took + 1500 * MS >= now { w + took } else { w });
        }
        if took > 100 * MS {
            self.say(format!("the card took {} ms for {what:?}", took / MS));
        }
    }
}

impl Wake for World {
    fn feeder(&self) {
        self.sim.wake(Who::Feeder);
    }
    fn cook(&self) {
        self.sim.wake(Who::Cook);
    }
    fn main(&self) {
        self.sim.wake(Who::Main);
    }
    fn voice(&self) {
        self.sim.wake(Who::Voice);
    }
}
impl Os for World {
    fn console(&self) -> Console {
        let c = &self.setup.costs;
        Console { new: c.new, model: 255, flat: false, lid: true, language: 1, memory: c.memory }
    }
    fn memory(&self) -> usize {
        self.count.left(self.setup.costs.memory)
    }
    fn card(&self) -> &dyn Files {
        &self.card
    }
    fn rom(&self) -> &dyn Files {
        &self.rom
    }
    fn micros(&self) -> u64 {
        self.sim.awake() / 1000
    }
    fn date(&self) -> Date {
        let first = Date { year: 2026, month: 12, day: 25, hour: 7, min: 0, sec: 0 };
        Date::from_seconds(first.seconds() + (self.sim.now() / SEC) as i64 + self.things().clock)
    }
    fn battery(&self) -> (u8, bool) {
        self.things().battery.unwrap_or((5 - (self.sim.now() / (3600 * SEC)).min(5) as u8, false))
    }
    fn wake(&self) -> Arc<dyn Wake> {
        match self.me.upgrade() {
            Some(w) => w,
            None => unreachable!("asked by one of its own threads"),
        }
    }
    fn wake_worker(&self) {
        self.sim.wake(Who::Worker);
    }
    fn microphone(&self) -> Option<Box<dyn ft_shell::senses::Microphone>> {
        Some(Box::new(Mike::new(self.me.clone())))
    }
    fn camera(&self) -> Option<Box<dyn ft_shell::senses::Camera>> {
        Some(Box::new(Lens::new(self.me.clone())))
    }
    fn volume(&self) -> u8 {
        self.things().volume
    }
    fn log(&self, line: &str) {
        self.say(format!("log: {line}"));
        let _desk = count_for(None);
        let mut t = self.things();
        t.log += line;
        t.log += "\n";
    }
    fn logged(&self) -> String {
        std::mem::take(&mut self.things().log)
    }
}
