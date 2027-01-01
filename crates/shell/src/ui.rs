// SPDX-License-Identifier: GPL-3.0-only
//! The main thread: what fingers and the console say goes into the rules, what the rules say goes to the engine and to the
//! worker, and the screens show what is there.
use crate::changes::Change;
use crate::kept::MOST;
use crate::model::{Alone, Real, Shown, LAST};
use crate::sleeves::Sleeves;
use crate::state::{Last, State};
use crate::stuck::Stuck;
use crate::trade::{News, Order, Pack, Package, Piece, Shared, Tiles, Wants};
use crate::voice::{Hands, Ring};
use crate::{cinema, song, Console, Happened, Os, Wishes, FAST, MUCH};
use alloc::{boxed::Box, collections::VecDeque, format, string::String, sync::Arc, vec::Vec};
use core::sync::atomic::Ordering::Relaxed;
use ft_base::spent::{self, Part};
use ft_base::sync::{Rx, Tx};
use ft_base::{files, Error};
use ft_draw::{Fill, Font, Group, List, Tex, Upload};
use ft_drawer::store::Song;
use ft_dsp::bands::{Bands, Needle};
use ft_dsp::Frame;
use ft_engine::{Control, Cue, Event, State as Engine, Track};
use ft_library::{covers, find::Hit, Loud};
use ft_play::{Act, Ask, Fact, Id, Notice, Player, Queue, Repeat, Saved, Sleep, Tags};
use ft_view::model::{Kind, Note, Now, Playing, Seeing, DUTIES, OWN, WAVE};
use ft_view::{art, words, Input, Intent, Keys, Model, Setting, Shelf};

#[cfg(test)]
use crate::tests::view::View;
#[cfg(not(test))]
use ft_view::View;

/// Settings are saved when nobody has turned them for so long.
const SETTLED: u64 = 2_000;
/// Battery and clock are asked for so often.
const STATUS: u64 = 500;
/// While music plays the main thread looks after it at least so often, even in the dark; and so often as long as the worker
/// has to wait until there is enough of it in hand.
const WATCH: u32 = 1_000;
const WATCH_START: u32 = 50;
/// A frame that took longer goes into the trouble log, at most one in ten seconds.
const SLOW_US: u64 = 40_000;
/// Pictures and scenes that nobody wants stay as long as all of them together are not larger.
const GROUPS: usize = 8 << 20;
/// The console waits so many milliseconds with a closed lid for what the pages of the drawer still write.
const FAREWELL: u64 = 5_000;
/// "Paused by the lid" is told so often.
const LID_STOPS: i32 = 2;
/// When the sound breaks off with more milliseconds than this in hand, it was not the card.
const LITTLE: u32 = 2_000;
/// So many gaps in one song are no accident.
const GAPS: u8 = 3;
/// A song that has got no further for so many milliseconds waits for somebody who does not answer. The card has been seen to
/// take 4.8 seconds. As long as it stays like this the listener is told again after `AGAIN`.
const SILENT: u32 = 12_000;
const AGAIN: u32 = 30_000;
/// So many milliseconds after the last touch the New ones go back to the ordinary clock.
const AT_IT: u64 = 5_000;
/// A jump that is over sooner needs no word.
const MOMENT: u64 = 700;

pub struct Ui {
    pub(crate) os: Arc<dyn Os>,
    console: Console,
    pub(crate) control: Control,
    pub(crate) tags: Tags,
    pub(crate) shown: Shown,
    /// `None` until the first frame with the lid open
    pub(crate) view: Option<View>,
    blank: List,

    state: State,
    pub(crate) save_at: Option<u64>,
    /// Packed music that fits into the memory
    packed: usize,

    // to and from the worker
    pub(crate) shared: Arc<Shared>,
    orders: Tx<Order>,
    late: VecDeque<Order>,
    news: Rx<News>,
    /// What was asked for last, and room for the next one
    wants: Wants,
    next: Wants,

    pub(crate) acts: Vec<Act>,
    intents: Vec<Intent>,
    /// Unplug and timer stops already reflected in the picture under the owner's finger.
    seen_stops: u32,
    /// Asked for before the library was there
    early: Vec<Intent>,
    /// The latest request for a whole shelf, until the first library and
    /// the hand in that same frame have both had their say.
    play_on_load: Option<(Shelf, bool)>,
    /// News from the engine that wait: for the library, or for the answer whether there is a card
    held: Vec<Event>,
    /// There is no card.
    gone: bool,
    /// Songs (their marks) that the engine was told to let go of, because their files get other names
    pub(crate) let_go: Vec<u64>,
    /// Numbers for the lists that are changed (`List::key`), and how many changes to lists were sent
    pub(crate) list_keys: u32,
    pub(crate) list_changes: u32,
    /// It went away under the present song, which has to be loaded once more to go on.
    pub(crate) dead: bool,

    /// What the engine calls the song that the rules mean
    tag: u32,
    /// The song that everything below belongs to
    present: Option<Id>,
    stuck: Stuck,
    pub(crate) follow: Option<Id>,
    /// Its beginning was told to the rules; `again`: it was loaded anew, so do not tell that it began
    began: bool,
    again: Option<u32>,
    cost: u8,
    /// The listener was told that the present song may be too much.
    warned: bool,
    /// How often its sound broke off although much of it was read
    gaps: u8,
    /// Failure and the song in the ear when it was reported.
    why: (Error, Option<Id>),
    /// Failures found while reading ahead, until the sound crosses the join.
    ahead: Vec<Note>,
    /// Milliseconds really heard of it, where the ear was last, and whether that was written down
    listened: u32,
    ear: u32,
    counted: bool,
    /// The same for the songs of the month, which count sooner (`ft_table::chart`)
    charted: bool,
    /// Song and place the ear was at, for how long already, and when that was looked at
    still: ((u32, u32, Option<u32>, Option<u8>), u32, u64),
    /// Since when the engine is on its way to a place, and from where
    leaves: Option<(u64, u32)>,

    /// Cover and words of the present song, cover of the next one
    pic: Option<Piece>,
    next_pic: Option<Piece>,
    /// Debounce the selected row before requesting an individual jacket. No reads on fast scrolling.
    browse: Option<(Id, u64)>,
    preview: Option<Piece>,
    words: Option<Piece>,
    /// Which words are shown or known to be missing
    words_key: Option<u64>,
    /// How often lyrics were written by the drawer when these were asked for
    written: u32,
    /// Large covers that came in, `None`: there is none
    large: Vec<(u64, Option<Tiles>)>,
    on_chip: Option<(u64, Tiles)>,

    /// Albums whose covers the screens want
    wanted: Vec<u32>,
    pub(crate) uploads: Vec<Upload>,
    fresh: Vec<(u16, Group)>,
    dropped: Vec<u16>,
    broken_groups: Vec<u16>,
    packs: Vec<Pack>,

    /// The question of the search that was asked last, and the one that the rows belong to
    question: u32,
    asked: String,
    answered: u32,

    /// The song waits until something else has been heard.
    pub(crate) waits: bool,
    pub(crate) ring: Option<Ring>,
    /// How often the alarm has come again by itself
    pub(crate) naps: u8,
    pub(crate) hands: Hands,
    /// When the song may have its loudness again after it has woken somebody
    pub(crate) loud_at: Option<u64>,

    pub(crate) lid: bool,
    /// When it was closed
    lid_at: u64,
    keys: Keys,
    may_sleep: bool,
    sensors: u8,
    quit: bool,
    status_at: u64,
    slow_at: u64,
    /// Until then somebody is at it: the New ones keep their faster clock.
    at_it: u64,
    /// The last error of the microphone that the log has
    mic_said: i32,
    needle: Needle,
    bands: Bands,
    sound: Vec<Frame>,
}
/// See `Ui::kept`: songs by their marks
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    pub settings: [i32; Setting::ALL.len()],
    pub song: Option<(u64, u32)>,
    pub queue: Vec<u64>,
    pub stars: Vec<u64>,
}
/// The ends that `start` ties together
pub struct Ends {
    pub shared: Arc<Shared>,
    pub orders: Tx<Order>,
    pub news: Rx<News>,
    pub control: Control,
    pub packed: usize,
    pub rate: f32,
}
/// Songs with a star, or those heard last: of the `known` ones what the screens say, because an order may still be on its way
/// to the card, of the others what the card says. How many at the end the card does not know yet.
fn join(card: Vec<Id>, shown: &mut Vec<Id>, known: &[bool]) -> usize {
    let has = |v: &[Id]| {
        let mut v = v.to_vec();
        v.sort_unstable();
        move |id: &Id| v.binary_search(id).is_ok()
    };
    let (on_card, here) = (has(&card), has(shown));
    let late: Vec<Id> = shown.iter().copied().filter(|id| !on_card(id)).collect();
    *shown = card.into_iter().filter(|id| here(id) || !known.get(*id as usize).is_some_and(|&k| k)).collect();
    shown.extend(&late);
    late.len()
}
impl Ui {
    /// `ended_badly`: the last run stopped in the middle of a song, so this one does not start it by itself.
    pub(crate) fn new(os: Arc<dyn Os>, state: State, ends: Ends, ended_badly: bool) -> Ui {
        let console = os.console();
        let seed = os.micros() as u32 ^ os.date().seconds() as u32;
        let last = state.last.clone().unwrap_or_default();
        let mut player = Player::new(Queue::new(seed));
        if state.last.is_some() {
            let saved = Saved { data: state.queue.clone() };
            match Player::restore(&saved, &Alone(last.mark)) {
                Ok(p) if p.queue.now().is_some() => player = p,
                _ => player.queue.start(Vec::from([LAST]), 0, Default::default()),
            }
        }
        let sleeves = Sleeves::new(if console.new { 1_000 } else { 192 });
        let mut ui = Ui {
            console,
            control: ends.control,
            tags: Tags::default(),
            shown: Shown::new(player, state.settings.clone(), last, sleeves),
            view: None,
            blank: List::default(),
            state,
            save_at: None,
            packed: ends.packed,
            shared: ends.shared,
            orders: ends.orders,
            late: VecDeque::new(),
            news: ends.news,
            wants: Wants::default(),
            next: Wants::default(),
            acts: Vec::new(),
            intents: Vec::new(),
            seen_stops: 0,
            early: Vec::new(),
            play_on_load: None,
            held: Vec::new(),
            gone: false,
            dead: false,
            let_go: Vec::new(),
            list_keys: 0,
            list_changes: 0,
            tag: 0,
            present: None,
            stuck: Stuck::default(),
            follow: None,
            began: false,
            again: None,
            cost: 0,
            warned: false,
            gaps: 0,
            why: (Error::Missing, None),
            ahead: Vec::new(),
            listened: 0,
            ear: 0,
            counted: false,
            charted: false,
            still: ((0, 0, None, None), 0, 0),
            leaves: None,
            pic: None,
            next_pic: None,
            browse: None,
            preview: None,
            words: None,
            words_key: None,
            written: ft_text::lyrics::changes(),
            large: Vec::new(),
            on_chip: None,
            wanted: Vec::new(),
            uploads: Vec::new(),
            fresh: Vec::new(),
            dropped: Vec::new(),
            broken_groups: Vec::new(),
            packs: Vec::new(),
            question: 0,
            asked: String::new(),
            answered: 0,
            waits: false,
            ring: None,
            naps: 0,
            hands: Hands::default(),
            loud_at: None,
            lid: false,
            lid_at: 0,
            keys: Keys(0),
            may_sleep: true,
            sensors: 0,
            quit: false,
            status_at: 0,
            slow_at: 0,
            at_it: 0,
            mic_said: 0,
            needle: Needle::default(),
            bands: Bands::new(ends.rate),
            sound: Vec::new(),
            os,
        };
        let now = ui.now();
        ui.shown.clocks.look(now, &ui.os.date());
        ui.shown.clocks.read(&ui.state.clocks);
        (ui.shown.status.new, ui.shown.status.language) = (console.new, console.language);
        ui.shown.status.model = console.model();
        ui.shown.status.wide = matches!(console.model, 0..=2 | 4 | 5);
        ui.apply(Setting::Eq);
        ui.apply(Setting::Guise);
        ui.apply(Setting::LidKeys);
        ui.apply(Setting::PauseOnUnplug);
        ui.apply(Setting::Language);
        let play = ui.shown.setting(Setting::AutoPlay) == 1 && !ended_badly;
        ui.ask(now, if play { Ask::Resume } else { Ask::Ready });
        ui.look();
        ui
    }
    /// Milliseconds
    pub(crate) fn now(&self) -> u64 {
        self.os.micros() / 1_000
    }

    /// Once for every picture, and at least as often as `Wishes::rest` says.
    pub fn frame(&mut self, i: &Input) -> Wishes {
        let start = self.os.micros();
        let now = start / 1_000;
        self.listen(now);
        self.announce_record(now);
        spent::on(Part::News, || self.read_news(now));
        self.engine(now);
        let film = self.film(now);
        let (voices, hands) = self.voices(now, i);
        let i = &hands;
        if self.shown.player.due(now) == Some(0) {
            self.fact(now, Fact::Tick);
        }
        let mut w = Wishes { rest: u32::MAX, ..Wishes::default() };
        let stops = self.shown.player.stops();
        let stopped = core::mem::replace(&mut self.seen_stops, stops) != stops;
        if stopped {
            self.play_on_load = None;
            // Silence the next notes of a wound toy too, until a fresh press.
            self.hands.quiet = true;
            self.control.hush(0.001);
            // The timer can expire after engine() sampled the song. A recording
            // started in this frame must not remember it as playing.
            if !self.shown.player.playing() && matches!(self.shown.playing, Playing::Yes | Playing::Loading) {
                self.shown.playing = Playing::Paused;
                self.shown.changed();
            }
        }
        self.wanted.clear();
        // what the screens know
        let mut seen = None;
        if self.lid {
            self.shut(now, i.keys);
        } else {
            self.status(now);
            self.meters(i.dt);
            self.shown.other.take();
            self.look();
            self.open();
            if let Some(view) = &mut self.view {
                let page = view.page();
                w.draw = view.frame(&self.shown, i, &mut self.intents);
                if i.keys.has(Keys::B) || view.page() != page {
                    self.play_on_load = None;
                }
                w.lights = view.lights();
                // Only the original 2DS shares one backlight. The New 2DS XL has a lid.
                w.lower = w.lights && ((self.console.flat && !self.console.lid) || view.lower());
                w.rest = view.rest();
                if w.lights {
                    view.covers(&mut self.wanted);
                    seen = Some(self.shown.stamp);
                }
            }
            let mut intents = core::mem::take(&mut self.intents);
            for intent in intents.drain(..) {
                // Pause was pressed against the last picture. If the plug or timer has
                // just done that job, a toggle here would start the sound again.
                if (stopped || self.hands.releasing_after_stop())
                    && matches!(intent, Intent::Toggle | Intent::Film(ft_view::model::Film::Run(true)))
                {
                    continue;
                }
                if self.play_on_load.is_some()
                    && matches!(
                        intent,
                        Intent::Play(..)
                            | Intent::PlayAll(..)
                            | Intent::PlayPicked(_)
                            | Intent::PlaySide(..)
                            | Intent::Relist(_)
                            | Intent::Toggle
                            | Intent::Next
                            | Intent::Prev
                            | Intent::Seek(_)
                            | Intent::SeekBy(_)
                            | Intent::ClearQueue
                            | Intent::Quit
                            | Intent::Film(_)
                    )
                {
                    self.play_on_load = None;
                }
                self.obey(now, intent);
            }
            if self.shown.loaded {
                if let Some((shelf, mixed)) = self.play_on_load.take() {
                    self.obey(now, Intent::PlayAll(shelf, mixed));
                }
            }
            self.intents = intents;
        }
        if self.shown.encore.active() {
            if self.broken_groups.contains(&art::ENCORE) {
                // The album is modal. With no stage there is no visible way
                // back, so restore the previous song and report the failure.
                self.end_credit(now, true);
                self.shown.say(Note::Skipped("Fliptune".into(), Error::Bad("credits room")));
            } else if !self.view.as_ref().is_some_and(View::in_credits) {
                self.end_credit(now, true);
            }
        }
        let ear = self.shown.ear.borrow().wanted || self.sensors & 4 != 0;
        if ear && !self.lid {
            w.rest = w.rest.min(16);
        }
        if !ear || self.quit {
            self.shown.ear.borrow_mut().close();
        }
        if self.quit {
            self.shown.sight.get_mut().close();
        }
        if self.shown.sight.get_mut().on() {
            // on the console every new picture wakes the main thread, a shot as well
            w.rest = w.rest.min(33);
        }
        self.keys = i.keys;
        self.look();
        self.scene(w.lights);
        w.rest = w.rest.min(self.browse(now, w.lights));
        w.rest = w.rest.min(self.want(w.lights));
        if self.save_at.is_some_and(|at| now >= at) {
            self.save();
        }
        self.hand_over();

        let playing = self.shown.player.playing();
        // what a page has not saved yet comes first, but a card that refuses it does not keep the console awake
        let works = self.shared.works.load(Relaxed) > 0;
        let owes = if self.lid {
            works && now < self.lid_at + FAREWELL
        } else {
            works || self.view.as_ref().is_some_and(|v| v.unsaved())
        };
        w.may_sleep = self.may_sleep && !owes && self.ring.is_none() && self.shown.clocks.left().is_none();
        w.pause_on_unplug = self.shown.player.pause_on_unplug();
        w.headset_remote = self.shown.setting(Setting::HeadsetRemote) == 1;
        w.rest = w.rest.min(voices);
        if self.lid && owes {
            w.rest = w.rest.min(50);
        }
        w.rest = w.rest.min(film);
        w.may_sleep &= !self.shown.cinema.runs() && !self.shown.encore.active();
        // A toy moves by itself, and the songs are being looked for: the first picture of a page or a theme is long as well.
        if w.lights && (i.any() || self.place().1.is_some() || !self.shown.loaded || self.shown.status.scan.is_some()) {
            self.at_it = now + AT_IT;
        }
        let left = if w.lights { self.at_it.saturating_sub(now) as u32 } else { 0 };
        w.fast = self.console.new && (playing && self.cost > FAST || self.shown.cinema.screen().is_some() || left > 0);
        if w.fast && left > 0 {
            w.rest = w.rest.min(left);
        }
        if w.lights {
            w.sensors = self.sensors | self.shown.setting(Setting::Tilt) as u8;
            if !self.console.flat {
                w.depth = i.depth * self.shown.setting(Setting::Depth) as f32 / 4.0;
                let deep = w.depth >= ft_table::DEPTH;
                if core::mem::replace(&mut self.shown.cinema.deep, deep) != deep {
                    // the film hears of it at once
                    w.rest = 0;
                }
            }
        }
        w.quit = self.quit;
        let due = self.shown.player.due(now).unwrap_or(u32::MAX);
        let save = self.save_at.map_or(u32::MAX, |at| at.saturating_sub(now) as u32);
        w.rest = w.rest.min(due).min(save).min(match self.shared.card(now as u32) {
            _ if !playing => u32::MAX,
            (_, true) => WATCH,
            _ => WATCH_START,
        });
        if !self.late.is_empty() {
            w.rest = w.rest.min(20);
        }
        if seen.is_some_and(|s| s != self.shown.stamp) {
            w.rest = 0;
        }
        let took = self.os.micros() - start;
        if took > SLOW_US && now >= self.slow_at {
            self.os.log(&format!("slow frame: {} ms", took / 1_000));
            self.slow_at = now + 10_000;
        }
        w
    }
    fn listen(&mut self, now: u64) {
        let mut ear = self.shown.ear.borrow_mut();
        let on = !self.lid && (ear.wanted || self.sensors & 4 != 0);
        if let Err(e) = ear.frame(now, on, || self.os.microphone()) {
            // it is tried again and again: once in the log is enough
            if core::mem::replace(&mut self.mic_said, e) != e {
                self.os.log(&format!("mic {e:08x}"));
            }
        }
        drop(ear);
        if !self.lid {
            let was = self.shown.sight.get_mut().seeing;
            if self.shown.sight.get_mut().frame(|| self.os.camera(), &mut self.uploads) {
                self.shown.repaint();
            }
            match self.shown.sight.get_mut().seeing {
                Seeing::Failed(e) if was != Seeing::Failed(e) => self.os.log(&format!("camera {e:08x}")),
                _ => {}
            }
        }
    }
    pub fn happened(&mut self, h: Happened) {
        let leaves = matches!(h, Happened::Away | Happened::Asleep | Happened::Closing | Happened::Lid(true));
        let unplug = h == Happened::Plug(false) && self.shown.player.pause_on_unplug();
        if leaves || unplug {
            self.play_on_load = None;
            // Button and toy samples have their own mixer, independent of both the song and the bell.
            self.control.hush(0.001);
            self.end_credit(self.now(), false);
        }
        self.film_happened(h);
        if leaves {
            self.shown.ear.borrow_mut().close();
            self.shown.sight.get_mut().close();
        }
        // a voice belongs to a page that is seen, the bell does not
        let waited = match h {
            Happened::Away | Happened::Asleep | Happened::Closing => {
                self.end_ring();
                self.leave_off()
            }
            _ if (unplug || h == Happened::Lid(true)) && self.ring.is_none() => self.leave_off(),
            Happened::Lid(false) => {
                self.silence();
                false
            }
            _ => false,
        };
        let now = self.now();
        self.engine(now);
        let played = self.shown.player.playing();
        let fact = match h {
            Happened::Lid(closed) => {
                (self.lid, self.lid_at) = (closed, now);
                Fact::Lid(closed)
            }
            Happened::Plug(in_) => {
                self.shown.status.plug = in_;
                Fact::Plug(in_)
            }
            Happened::Away => Fact::Away,
            Happened::Back => Fact::Back,
            Happened::Asleep => Fact::Asleep,
            Happened::Awake => Fact::Awake,
            Happened::Closing => {
                self.ask(now, Ask::Pause);
                Fact::Tick
            }
        };
        self.fact(now, fact);
        if waited && self.shown.player.playing() {
            self.control.resume();
        }
        if leaves {
            let mut intents = core::mem::take(&mut self.intents);
            if let Some(view) = &mut self.view {
                if matches!(h, Happened::Lid(true) | Happened::Asleep) {
                    view.lid_shut();
                }
                view.hand_in(&mut intents);
            }
            intents.drain(..).for_each(|i| self.obey(now, i));
            self.intents = intents;
        }
        if h == Happened::Lid(true)
            && played
            && !self.shown.player.playing()
            && self.shown.settings.lid_stops < LID_STOPS
        {
            self.shown.settings.lid_stops += 1;
            self.shown.say(Note::Lid);
        }
        if let (Happened::Back | Happened::Lid(false), Some(view)) = (h, &mut self.view) {
            view.again();
        }
        self.look();
        self.hand_over();
        if h == Happened::Closing {
            // Include anything the view handed in on the way out.
            self.save_state(true);
            // nobody waits for a song that is still being unpacked
            self.control.stop();
        }
    }
    /// Songs in the lists, and whether the whole card has been looked at
    pub fn listed(&self) -> (usize, bool) {
        let m = &self.shown;
        (m.lib.songs().len(), m.loaded && ft_view::model::Model::status(m).scan.is_none())
    }
    /// What the lists say about a scan: songs read, songs found
    pub fn reading(&self) -> Option<(u32, u32)> {
        self.shown.status.scan
    }
    /// For `tools/desk`, which compares it with the ear: what the engine does, at the place and under the name that are shown.
    pub fn heard(&self) -> (ft_engine::Now, &str) {
        let (id, ms) = self.shown.player.place().unwrap_or((LAST, 0));
        (ft_engine::Now { ms, ..self.control.now() }, self.shown.names(id).0)
    }
    /// For `tools/desk`: the tone is as it was recorded (not lifted up to the soft ceiling either) and no piece of a song is
    /// repeated, so an ear can measure every joint.
    pub fn as_recorded(&self) -> bool {
        self.shown.gains(self.shown.setting(Setting::Eq)) == [0; ft_view::model::BANDS]
            && self.shown.setting(Setting::Guise) == 0
            && self.shown.player.ab().1.is_none()
            && self.shown.song().is_none_or(|id| id == LAST || self.shown.gain(id) <= 1.0)
    }
    /// For `tools/desk`: a small radio plays the song, and that has no deep notes.
    pub fn as_radio(&self) -> bool {
        ft_dsp::guise::Kind::ALL[self.shown.setting(Setting::Guise) as usize] == ft_dsp::guise::Kind::Radio
    }
    /// For `tools/desk`: milliseconds of this music that must be in hand while the card is written to
    pub fn for_writing(&self) -> u32 {
        self.shared.for_writing()
    }
    /// The owner wants to hear it, it may still be loading.
    pub fn playing(&self) -> bool {
        self.shown.player.playing()
    }
    /// Bind each click sequence to the current song, play state and stop counter.
    /// Recording, films, alarms and the credits own their audio controls.
    pub fn headset_target(&self) -> Option<(Id, bool, u32)> {
        let m = &self.shown;
        if self.quit
            || !m.loaded
            || m.setting(Setting::HeadsetRemote) != 1
            || self.ring.is_some()
            || m.ear.borrow().wanted
            || self.sensors & 4 != 0
            || m.encore.active()
            || m.cinema.screen().is_some()
            || m.cinema.has_engine()
            || self.seen_stops != m.player.stops()
        {
            return None;
        }
        Some((m.player.queue.now()?, m.player.playing(), m.player.stops()))
    }
    pub fn headset_button(&mut self, key: ft_play::HeadsetKey) {
        if self.headset_target().is_none() {
            return;
        }
        self.play_on_load = None;
        self.shown.player.headset(self.now(), key, &mut self.acts);
        self.run();
    }
    pub fn headset_unavailable(&mut self) {
        self.shown.say(Note::RemoteUnavailable);
    }
    /// For `tools/desk`: in the next frame with lit screens, as if it had been chosen on them.
    pub fn want_too(&mut self, i: Intent) {
        self.intents.push(i);
    }
    /// For `tools/desk`: what has to be the same after a restart. `None` before the library is there.
    pub fn kept(&self) -> Option<Kept> {
        let m = &self.shown;
        let of = |ids: &[Id]| ids.iter().map(|&id| m.lib.mark(id)).collect();
        let queue: Vec<Id> = (0..m.player.queue.len()).filter_map(|i| m.player.queue.row(i)).map(|r| r.id).collect();
        m.loaded.then(|| Kept {
            settings: Setting::ALL.map(|s| m.setting(s)),
            song: m.player.place().map(|(id, ms)| (m.lib.mark(id), ms)),
            queue: of(&queue),
            stars: of(&m.stars),
        })
    }
    /// The page, and of the drawer the one that lies open, for `tools/desk`
    pub fn place(&self) -> (u32, Option<u8>) {
        (self.inside().0, self.view.as_ref().and_then(|v| v.toy()))
    }
    pub fn lists(&self) -> (&List, &List) {
        self.view.as_ref().map_or((&self.blank, &self.blank), |v| (&v.top, &v.bottom))
    }
    /// The picture chip has stopped for good: the last words, to be painted by hand
    pub fn stopped(&mut self) -> (List, List) {
        self.view.as_mut().map_or_else(Default::default, |v| v.stopped(&self.shown))
    }
    /// The page (as `ft_view::skin::Page` counts them) and the song at the ear, for tests that look in from outside
    pub fn inside(&self) -> (u32, Now<'_>) {
        (self.view.as_ref().map_or(0, |v| v.page() as u32), self.shown.now())
    }
    /// What there is to do, for the numbers that the console keeps about itself: the theme, how many songs are known, and
    /// whether the card is being looked through
    pub fn work(&self) -> (u8, u32, bool) {
        let m = &self.shown;
        (m.setting(Setting::Theme) as u8, m.lib.len() as u32, m.status.scan.is_some())
    }
    /// For the renderer, right after a frame has begun
    pub fn uploads(&mut self) -> Vec<Upload> {
        let mut all = core::mem::take(&mut self.uploads);
        if let Some(v) = &mut self.view {
            all.extend(v.uploads());
        }
        all
    }
    /// Groups of assets that came in (number, file) and ones that are not needed any more. Between `frame` and drawing: the
    /// lists use the new ones already.
    pub fn groups(&mut self) -> (Vec<(u16, Group)>, Vec<u16>) {
        (core::mem::take(&mut self.fresh), core::mem::take(&mut self.dropped))
    }

    // Rules and engine

    pub(crate) fn ask(&mut self, now: u64, a: Ask) {
        self.shown.player.ask(now, a, &mut self.acts);
        if !self.ahead.is_empty() && self.acts.iter().any(|a| matches!(a, Act::Follow(_))) {
            self.ahead.clear();
        }
        self.run();
    }
    fn fact(&mut self, now: u64, f: Fact) {
        self.shown.player.fact(now, f, &mut self.acts);
        self.run();
    }
    pub(crate) fn run(&mut self) {
        let mut acts = core::mem::take(&mut self.acts);
        let starts = |a: &Act| matches!(a, Act::Play { .. } | Act::Seek(_) | Act::Resume);
        if self.shown.player.playing() && acts.iter().any(starts) {
            // from this moment on, not only from the next frame on
            self.shared.set_safe(0, Some(0));
        }
        for a in acts.drain(..) {
            self.order(a);
        }
        self.acts = acts;
    }
    pub(crate) fn order(&mut self, a: Act) {
        if self.shown.encore.active() && matches!(a, Act::Play { .. } | Act::Stop | Act::Resume | Act::Cut) {
            self.shown.encore.forget();
            if self.shown.encore.reset_fade() {
                self.control.fade(1.0, 60);
            }
            self.shown.changed();
        }
        if matches!(a, Act::Play { .. } | Act::Stop) {
            self.ahead.clear();
        }
        if self.waits && matches!(a, Act::Play { run: true, .. } | Act::Resume) {
            // it is wanted now, and not when the other sound is over
            self.control.say(None);
            self.waits = false;
        }
        if matches!(a, Act::Play { run: true, .. } | Act::Resume) && self.loud_at.take().is_some() {
            self.control.fade(1.0, 300);
        }
        match a {
            Act::Play { id, from_ms, run } => {
                self.shown.cinema.lost_engine();
                (self.began, self.dead, self.follow) = (false, false, None);
                self.tag = self.tags.play(id);
                self.control.play(self.track(self.tag, id), from_ms, run);
            }
            Act::Follow(next) if self.shown.cinema.has_engine() || self.shown.encore.active() => self.follow = next,
            Act::Follow(next) => {
                self.follow = next;
                let track = next.map(|id| {
                    let tag = self.tags.follow(id);
                    self.track(tag, id)
                });
                self.control.follow(track);
                self.next_pic = next.map(|id| self.pieces(id).0);
            }
            Act::Pause if self.shown.cinema.has_engine() || self.shown.encore.active() => {}
            Act::Pause => self.control.pause(),
            Act::Resume if self.dead => self.reload(true),
            Act::Resume => self.control.resume(),
            Act::Cut => self.control.cut(),
            // told to the engine when the song is loaded again
            Act::Seek(_) | Act::Ab(_) if self.shown.cinema.has_engine() || self.shown.encore.active() => {}
            Act::Seek(ms) => self.control.seek(ms),
            Act::Stop => self.control.stop(),
            Act::Ab(piece) => self.control.ab(piece),
            Act::Fade(v, ms) => self.control.fade(v, ms),
            Act::MaySleep(may) => self.may_sleep = may,
            Act::Lights(_) => {}
            Act::Save => self.save(),
            Act::Tell(n) => match n {
                Notice::Skipped(id) => {
                    let name = String::from(self.shown.names(id).0);
                    let (why, heard) = self.why;
                    let note = Note::Skipped(name, why);
                    if heard != Some(id) && heard == self.shown.song() {
                        // The same bound as the strip in Shown::say.
                        if self.ahead.len() < 4 {
                            self.ahead.push(note);
                        }
                    } else {
                        self.shown.say(note);
                    }
                }
                Notice::NoRoom => self.shown.say(Note::NoRoom),
                Notice::GaveUp => self.shown.say(Note::GaveUp),
                Notice::PlugOut => self.shown.say(Note::PlugOut),
                // seen on the buttons
                _ => {}
            },
        }
    }
    fn track(&self, tag: u32, id: Id) -> Track {
        if id == LAST {
            let l = &self.shown.last;
            return Track { id: tag, path: l.path.as_str().into(), part: l.part, gain: l.gain, measure: false };
        }
        let s = self.shown.lib.song(id);
        let (gain, measure) = (self.shown.gain(id), self.shown.to_measure(id));
        Track { id: tag, path: s.source().into(), part: s.part, gain, measure }
    }
    /// Gives the present song to the engine once more, at its place.
    pub(crate) fn reload(&mut self, run: bool) {
        let Some((id, ms)) = self.shown.player.place() else { return };
        self.tag = self.tags.play(id);
        self.again = self.began.then_some(self.tag);
        self.dead = false;
        self.shown.cinema.lost_engine();
        self.control.play(self.track(self.tag, id), ms, run);
        self.order(Act::Follow(self.follow));
        if let (Some(a), Some(b)) = self.shown.player.ab() {
            self.control.ab(Some((a, b)));
        }
    }
    /// What the engine has to say
    fn engine(&mut self, now: u64) {
        if self.shown.settings.music_ms < crate::encore::GOAL {
            let film = self.shown.cinema.has_engine();
            let clock = self.control.music_ms();
            if self.shown.encore.count(&mut self.shown.settings, clock, film) {
                self.save_at = Some(now);
            }
        }
        while let Some(e) = self.control.poll() {
            self.event(now, e, false);
        }
        let n = self.control.now();
        if self.shown.encore.active() {
            let e = &mut self.shown.encore;
            if n.id == e.tag && !e.menu.finished && !e.menu.opening && n.state != Engine::Loading {
                e.menu.ms = n.ms;
            }
            // The record is cued in pause while its stage is loaded. No frames
            // drain then. Waiting for buffered sound would block the stage itself.
            let runs = !e.menu.opening && !e.menu.finished && !e.menu.paused;
            self.shared.set_safe(now as u32, runs.then_some(n.safe_ms));
            self.shown.playing = if self.shown.song().is_some() { Playing::Paused } else { Playing::Nothing };
            (self.leaves, self.shown.way) = (None, None);
            return;
        }
        if self.shown.cinema.has_engine() {
            self.shared.set_safe(now as u32, self.shown.cinema.runs().then_some(n.safe_ms));
            self.shown.playing = if self.shown.song().is_some() { Playing::Paused } else { Playing::Nothing };
            (self.leaves, self.shown.way) = (None, None);
            return;
        }
        let on = self.shown.player.playing();
        // an empty engine needs no card; it may be that everybody waits for the answer to why it is empty
        self.shared.set_safe(now as u32, (on && n.state != Engine::Empty).then_some(n.safe_ms));
        let id = self.tags.song(n.id).filter(|&id| Some(id) == self.shown.song());
        self.shown.playing = match n.state {
            _ if self.shown.song().is_none() => Playing::Nothing,
            _ if !on || self.waits => Playing::Paused,
            Engine::Playing => Playing::Yes,
            _ => Playing::Loading,
        };
        self.silent(now, &n);
        self.way(now, &n);
        if id.is_none() || n.state == Engine::Empty {
            return;
        }
        if n.len_ms > 0 {
            self.shown.len_ms = n.len_ms;
        }
        if self.present == id && song::active_format(&mut self.shown.format, n.audio) {
            self.shown.last.format.clone_from(&self.shown.format);
            self.shown.repaint();
        }
        // only the open file says how strongly an APE was packed; after a gap nobody believes in estimates any more
        if let Some(work) = n.work.filter(|&w| self.cost < u8::MAX && self.cost != w) {
            (self.cost, self.shown.last.cost) = (work, work);
        }
        if !self.console.new && !self.warned && self.gaps == 0 && n.state == Engine::Playing && self.cost > MUCH {
            self.warned = true;
            self.shown.say(Note::Much);
        }
        self.fact(now, Fact::At { ms: n.ms, len_ms: n.len_ms });
        // jumps do not count as heard
        let step = n.ms.wrapping_sub(self.ear);
        if step < 3_000 {
            self.listened += step;
        }
        self.ear = n.ms;
        if n.len_ms > 0 && self.listened > n.len_ms / 2 {
            self.count();
        }
        if !self.charted && ft_table::chart::counts(self.listened, n.len_ms) {
            self.charted = true;
            let mut out = Vec::new();
            ft_table::chart::count(&self.shown, id.unwrap_or(LAST), &mut out);
            out.into_iter().for_each(|i| self.obey(now, i));
        }
    }
    /// Says so when nothing is heard although a song plays: buttons that go on as if nothing were the matter are no answer.
    fn silent(&mut self, now: u64, n: &ft_engine::Now) {
        let (at, ms, seen) = &mut self.still;
        // while Rosalina's menu holds all threads up the clock goes on, so one look counts for a second at most
        let more = now.saturating_sub(core::mem::replace(seen, now)).min(1_000) as u32;
        let here = (n.id, n.ms, n.way, n.opened);
        // `Paused` although a song is wanted: something of its own is heard in its place
        let plays = matches!(self.shown.playing, Playing::Yes | Playing::Loading) && n.state != Engine::Paused;
        if !plays || self.lid || core::mem::replace(at, here) != here {
            if core::mem::take(ms) >= SILENT {
                self.shown.unsay(&Note::Silent)
            }
            return;
        }
        *ms += more;
        if *ms >= SILENT + AGAIN {
            *ms = SILENT;
        } else if *ms < SILENT || *ms - more >= SILENT {
            return;
        }
        self.shown.say(Note::Silent);
        self.os.log(&format!("no sound for {} s: {:?}, {} ms ready", SILENT / 1_000, n.state, n.safe_ms));
    }
    /// Tells how far a jump of computed music or the unpacking of a song has got, when it takes longer than a moment.
    fn way(&mut self, now: u64, n: &ft_engine::Now) {
        let on = n.way.or(n.opened.map(|_| 0)).filter(|_| self.shown.playing == Playing::Loading);
        let Some(at) = on else {
            (self.leaves, self.shown.way) = (None, None);
            return;
        };
        let (since, from) = *self.leaves.get_or_insert((now, at));
        if now.saturating_sub(since) < MOMENT {
            return;
        }
        self.shown.way = Some(match n.opened {
            Some(part) => (part, None),
            None => {
                // back to an earlier place it begins again at the start, or at a place that it has kept
                let from = from.min(at);
                let part = u64::from(at - from) * 100 / u64::from(n.ms.saturating_sub(from).max(1));
                (part.min(99) as u8, Some(n.ms))
            }
        });
    }
    /// The present song counts as heard.
    fn count(&mut self) {
        let Some(id) = self.shown.song().filter(|&id| id != LAST && !self.counted) else { return };
        self.counted = true;
        self.shown.recent.retain(|&r| r != id);
        self.shown.recent.insert(0, id);
        self.shown.recent.truncate(200);
        self.shown.changed();
        self.send(Order::Heard(self.shown.lib.mark(id), self.os.date()));
    }
    /// `sure`: there is a card, so a failure is the fault of the file.
    fn event(&mut self, now: u64, e: Event, sure: bool) {
        let tag = match e {
            Event::Began { id } | Event::Length { id, .. } | Event::Finished { id } | Event::Failed { id, .. } => id,
            Event::Loud { id, .. } => id,
            Event::Dry { .. } if self.shown.cinema.has_engine() || self.shown.encore.active() => return,
            Event::Dry { ms } => return self.dry(ms),
        };
        if self.shown.encore.active() && tag == self.shown.encore.tag {
            match e {
                Event::Finished { .. } => {
                    // Leave the last page readable once the lights have gone out.
                    self.shown.encore.menu.finished = true;
                    self.shown.encore.menu.ms = 90_901;
                    self.shown.changed();
                }
                Event::Failed { why, .. } => {
                    self.shown.say(Note::Skipped("Fliptune".into(), why));
                    self.end_credit(now, true);
                }
                _ => {}
            }
            return;
        }
        if tag == cinema::TAG {
            return self.film_said(&e);
        }
        let Some(id) = self.tags.song(tag).filter(|_| !self.dead) else { return };
        if !sure && !self.held.is_empty() {
            return self.held.push(e); // one after the other
        }
        let join = match e {
            Event::Began { .. } => (self.began || tag != self.tag) && self.follow == Some(id),
            Event::Finished { .. } => tag == self.tag,
            _ => false,
        };
        if join {
            for note in self.ahead.drain(..) {
                self.shown.say(note);
            }
        }
        match e {
            Event::Began { .. } => {
                if self.again.take() == Some(tag) {
                    return;
                }
                self.tags.began(tag);
                self.tag = tag;
                (self.began, self.listened, self.ear, self.counted, self.charted) = (true, 0, 0, false, false);
                self.shown.len_ms = 0;
                self.fact(now, Fact::Began(id));
                self.send(Order::Playing);
            }
            Event::Finished { .. } | Event::Failed { .. } if id == LAST && !self.shown.loaded => self.held.push(e),
            Event::Finished { .. } => self.fact(now, Fact::Finished(id)),
            Event::Loud { is, .. } => {
                if let Some(l) = self.shown.loud.get_mut(id as usize) {
                    *l = Loud::new(is.lufs, is.peak);
                    let l = *l;
                    self.send(Order::Loud(self.shown.lib.mark(id), l));
                }
            }
            Event::Failed { why: Error::Io(_) | Error::Missing | Error::Short, .. } if !sure => {
                self.held.push(e);
                self.send(Order::Check);
            }
            Event::Failed { why, .. } => {
                // a song that is in no library any more has no format
                let known = (id as usize) < self.shown.lib.len();
                let format = if known { song::format(&self.shown.lib.song(id)) } else { String::new() };
                self.os.log(&format!("cannot play {format}: {why}"));
                self.why = (why, self.shown.song());
                if !self.shown.broken.contains(&id) {
                    self.shown.broken.push(id);
                }
                self.shown.repaint();
                // Merely loading a paused song in a build without its decoder must not advance the saved queue.
                // Resume will open it again and report the failure at its turn.
                if !ft_media::ALL_CODECS
                    && tag == self.tag
                    && !self.began
                    && !self.shown.player.playing()
                    && matches!(why, Error::Unsupported(_))
                {
                    self.dead = true;
                    return;
                }
                self.fact(now, Fact::Failed(id));
            }
            _ => {}
        }
    }
    /// There was a gap in the sound.
    fn dry(&mut self, ms: u32) {
        self.os.log(&format!("gap in the sound: {ms} ms, {}", self.shown.format));
        let n = self.control.now();
        if n.safe_ms < LITTLE
            && !(n.resident
                && self.began
                && self.tag == n.id
                && n.ms >= 1_000
                && n.way.is_none()
                && n.opened.is_none()
                && self.shown.player.playing())
        {
            return; // a slow card or a program that is still starting or seeking
        }
        // It takes longer to decode than to listen to, whatever `song::cost` thought: from now on with the fast clock.
        (self.cost, self.shown.last.cost) = (u8::MAX, u8::MAX);
        self.gaps = self.gaps.saturating_add(1);
        if self.gaps == GAPS {
            self.shown.say(Note::Heavy);
        }
    }
    /// Lets the news of the engine go on that had to wait.
    fn release(&mut self, now: u64, sure: bool) {
        for e in core::mem::take(&mut self.held) {
            self.event(now, e, sure);
        }
    }

    // What the owner wants

    fn obey(&mut self, now: u64, i: Intent) {
        // Only shelves whose meaning survives the first index. Row numbers
        // and the results of a search may refer to something else by then.
        if !self.shown.loaded {
            if let Intent::PlayAll(
                shelf @ (Shelf::Songs
                | Shelf::Albums
                | Shelf::Artists
                | Shelf::Genres
                | Shelf::Lists
                | Shelf::Stars
                | Shelf::Recent),
                mixed,
            ) = i
            {
                self.play_on_load = Some((shelf, mixed));
                return;
            }
        }
        let waits = matches!(
            i,
            Intent::Next
                | Intent::Prev
                | Intent::Shuffle(_)
                | Intent::Repeat(_)
                | Intent::Remove(_)
                | Intent::Move(..)
                | Intent::ClearQueue
                | Intent::NewList(_, true)
                | Intent::Star(LAST, _)
        );
        if waits && !self.shown.loaded {
            return self.early.push(i);
        }
        let Some(i) = self.film_first(i) else { return };
        self.carry_out(now, i);
        if self.shown.refused.take() {
            self.shown.say(Note::NoRoom);
        }
    }
    fn carry_out(&mut self, now: u64, i: Intent) {
        match i {
            Intent::Film(what) => self.film_wants(now, what),
            Intent::Play(Shelf::Queue, row) => self.ask(now, Ask::Go(row as usize)),
            Intent::Play(shelf, row) => {
                let (mut songs, at, from) = self.shown.play(shelf, row);
                let Some(at) = self.shown.available(&mut songs, Some(at)) else { return };
                self.ask(now, Ask::Start { songs, at, from });
            }
            Intent::PlayAll(shelf, mixed) => {
                let (mut songs, from) = self.shown.all(shelf);
                if self.shown.available(&mut songs, None).is_none() {
                    return;
                }
                self.ask(now, Ask::Shuffle(mixed));
                self.ask(now, Ask::Start { songs, at: if mixed { usize::MAX } else { 0 }, from });
            }
            Intent::PlayPicked(mut songs) => {
                if !self.shown.loaded || songs.len() > self.shown.list_limit() {
                    return;
                }
                // A rescan or a decoder error may have invalidated a pick.
                songs.retain(|&id| {
                    (id as usize) < self.shown.lib.len()
                        && !self.shown.lib.is_broken(id)
                        && !self.shown.broken.contains(&id)
                });
                if self.shown.available(&mut songs, None).is_some() {
                    self.ask(now, Ask::PlayPicked(songs));
                }
            }
            Intent::PlaySide(mut songs, at) => {
                let Some(at) = self.shown.available(&mut songs, Some(at as usize)) else { return };
                self.ask(now, Ask::Shuffle(false));
                self.ask(now, Ask::Start { songs, at, from: ft_play::Origin::Tape });
            }
            Intent::Relist(mut songs) => {
                if self.shown.available(&mut songs, None).is_some() {
                    self.ask(now, Ask::Relist(songs));
                }
            }
            Intent::Toggle => self.ask(now, Ask::Toggle),
            Intent::Next => self.ask(now, Ask::Next),
            Intent::Prev => self.ask(now, Ask::Prev),
            Intent::Seek(ms) => self.ask(now, Ask::Seek(ms)),
            Intent::Attenuate(db) => {
                self.control.volume(if db <= -41 { 0.0 } else { libm::powf(10., db.min(0) as f32 / 20.) });
            }
            Intent::SeekBy(ms) => self.ask(now, Ask::SeekBy(ms)),
            Intent::Push(id, true) if self.shown.leaving.contains(&id) => return,
            Intent::Push(id, on) => self.ask(now, if on { Ask::Push(id) } else { Ask::Unpush(id) }),
            Intent::Append(shelf, row) => {
                let kind = self.shown.row(shelf, row).map(|r| r.kind);
                let mut songs = match kind {
                    Some(Kind::Song(id)) => Vec::from([id]),
                    Some(k) => self.shown.inside(k).unwrap_or_default(),
                    None => return,
                };
                if self.shown.available(&mut songs, None).is_some() {
                    self.ask(now, Ask::Append(songs));
                }
            }
            Intent::Star(id, on) => self.star(id, on),
            Intent::Remove(row) => self.ask(now, Ask::Remove(row as usize)),
            Intent::Move(from, to) => self.ask(now, Ask::Shift(from as usize, to as usize)),
            Intent::ClearQueue => self.ask(now, Ask::Clear),
            Intent::Shuffle(on) => self.ask(now, Ask::Shuffle(on)),
            Intent::Repeat(n) => self.ask(now, Ask::Repeat([Repeat::Off, Repeat::All, Repeat::One][n.min(2) as usize])),
            Intent::Ab => self.ask(now, Ask::Ab),
            Intent::Sleep(m) => self.ask(now, Ask::Sleep(m.map(Sleep::Minutes))),
            Intent::SleepAfterSong => self.ask(now, Ask::Sleep(Some(Sleep::EndOfSong))),
            Intent::Search(text) => {
                self.question += 1;
                self.shown.status.searching = true;
                self.asked.clone_from(&text);
                // more letters than the last one, which nobody has begun with: only the newest question counts
                self.late.retain(|o| !matches!(o, Order::Find(..)));
                self.send(Order::Find(self.question, text));
            }
            Intent::Set(s, v) => {
                if s == Setting::HeadsetRemote && v == 1 && self.shown.setting(s) == 0 {
                    self.shown.say(Note::RemoteMic);
                }
                self.shown.settings.set(s, v);
                self.apply(s);
                self.save_at = Some(now + SETTLED);
            }
            Intent::Gains(gains) => {
                self.shown.settings.gains = gains.map(|g| g.clamp(-24, 24));
                if self.shown.setting(Setting::Eq) == OWN {
                    self.apply(Setting::Eq);
                }
                self.save_at = Some(now + SETTLED);
            }
            Intent::Duty(button, duty) => {
                if let Some(d) = self.shown.settings.duties.get_mut(button as usize).filter(|_| duty < DUTIES) {
                    *d = duty;
                }
                self.save_at = Some(now + SETTLED);
            }
            Intent::Credit(choice) => self.credit(now, choice),
            Intent::Record(action) => self.record(now, action),
            Intent::Rescan => self.send(Order::Rescan),
            Intent::Why(id) if id != LAST => {
                let (title, path) = (self.shown.names(id).0.into(), self.shown.lib.song(id).source().into());
                self.send(Order::Why(path, title))
            }
            Intent::Why(_) => {}
            Intent::Sound(sound, gain, pan, speed) => return self.sound(sound, gain, pan, speed),
            Intent::Hush => return self.control.hush(0.1),
            Intent::Sensors(bits) => self.sensors = bits,
            Intent::Ear(on) => self.shown.ear.borrow_mut().wanted = on,
            Intent::Quit => self.quit = true,
            Intent::Work(work) => {
                self.shared.works.fetch_add(1, Relaxed);
                return self.send(Order::Page(work));
            }
            Intent::Eye(eye) => self.shown.sight.get_mut().want(eye),
            Intent::Shoot(what) => self.shown.sight.get_mut().shoot(what),
            Intent::Say(say) => self.say(say),
            Intent::SayMore(v) => {
                if self.ring.is_none() && self.waits {
                    self.control.say_more(v.rate, v);
                }
            }
            Intent::Wake(which, wake) => {
                self.shown.clocks.set(which, wake);
                self.save_at = Some(now + SETTLED);
            }
            Intent::Keep(n, bytes) => return self.keep(n, bytes),
            Intent::Look => return self.send(Order::Change(Change::Look)),
            change => self.edit(now, change),
        }
        self.shown.changed();
    }
    fn keep(&mut self, n: u8, bytes: Vec<u8>) {
        if bytes.len() > MOST {
            return self.os.log(&format!("page {n} keeps too much: {}", bytes.len()));
        }
        if self.shown.kept.1.get(&n) != Some(&bytes) {
            self.shown.kept.1.insert(n, bytes.clone());
            self.send(Order::Keep(n, bytes));
        }
    }
    fn star(&mut self, id: Id, on: bool) {
        let m = &mut self.shown;
        let Some(star) = m.starred.get_mut(id as usize).filter(|s| **s != on) else { return };
        *star = on;
        if on {
            m.stars.push(id);
        } else {
            m.stars.retain(|&s| s != id);
        }
        let mark = m.lib.mark(id);
        self.send(Order::Star(mark, on));
    }
    /// A setting that somebody else has to know
    fn apply(&mut self, s: Setting) {
        let v = self.shown.setting(s);
        match s {
            Setting::Eq => self.control.eq(self.shown.gains(v).map(|half| half as f32 * 0.5)),
            Setting::Guise => self.control.guise(ft_dsp::guise::Kind::ALL[v as usize]),
            Setting::LidKeys => self.shown.player.set_lid_keys(v == 1),
            Setting::PauseOnUnplug => self.shown.player.set_pause_on_unplug(v == 1),
            Setting::Language => {
                self.send(Order::Sort(ft_text::Order::of(ft_view::screens::Screens::tongue(&self.shown))))
            }
            Setting::Level if self.shown.cinema.has_engine() || self.shown.encore.active() => {}
            Setting::Level if self.shown.loaded && self.shown.song().is_some() => {
                self.reload(self.shown.player.playing());
                self.present = None;
            }
            _ => {}
        }
    }
    fn sound(&mut self, sound: u16, gain: f32, pan: f32, speed: f32) {
        if self.hands.quiet {
            return;
        }
        let (group, n) = (sound >> 8, sound & 0xFF);
        // the opening has a setting of its own
        let loud = match self.shown.setting(Setting::Clicks) {
            _ if group == art::FACE => 1.0,
            0 => return,
            1 => 0.4,
            3 if self.shown.cinema.runs() => return,
            3 if matches!(self.shown.now().state, Playing::Loading | Playing::Yes) => return,
            _ => 1.0,
        };
        if let Some(p) = self.packs.iter().find(|p| p.group == group && n < p.count) {
            let cue = Cue { sound: p.first + n, gain: gain * loud, pan, speed };
            // Both channels come from the same pack. Older single-channel packs still play centred.
            let right = art::face_snd::MUSIC_RIGHT & 0xFF;
            if sound == art::face_snd::MUSIC && right < p.count {
                self.control.stereo(cue, p.first + right);
            } else {
                self.control.cue(cue);
            }
        }
    }
    /// The lid is closed: only the buttons on the edge can be reached.
    fn shut(&mut self, now: u64, keys: Keys) {
        if self.view.as_ref().is_some_and(View::locked) {
            return;
        }
        let new = Keys(keys.0 & !self.keys.0);
        if new.has(Keys::L | Keys::ZL) {
            self.ask(now, Ask::Prev);
        } else if new.has(Keys::R | Keys::ZR) {
            self.ask(now, Ask::Next);
        }
    }

    // What the screens show

    fn status(&mut self, now: u64) {
        let (p, s) = (&self.shown.player, &mut self.shown.status);
        s.loud = self.os.volume();
        s.after_song = p.after_song();
        s.sleep = p.sleep_left(now).filter(|_| !s.after_song).map(|ms| ms.div_ceil(60_000) as u16);
        // a second hand has to step when the second begins
        s.date = self.os.date();
        if now >= self.status_at {
            self.status_at = now + STATUS;
            (s.battery, s.charging) = self.os.battery();
        }
    }
    fn meters(&mut self, ms: u32) {
        let [needle, bands, wave] = [0, 1, 2].map(|i| self.shown.looked[i].take());
        if !needle && !bands && !wave {
            return;
        }
        self.sound.resize(1024, Frame::default());
        let n = if self.shown.playing == Playing::Yes { self.control.heard(&mut self.sound) } else { 0 };
        let heard = &self.sound[..n];
        if needle {
            self.needle.run(heard, ms);
            self.shown.needle = self.needle.now;
        }
        if bands {
            self.bands.run(&heard[n.saturating_sub(512)..], ms, &mut self.shown.bands);
        }
        if wave {
            self.shown.wave = pictured(heard);
        }
    }
    /// Another song may be the present one: everything that belongs to it.
    fn look(&mut self) {
        let song = self.shown.song();
        if song != self.present {
            self.present = song;
            self.shown.changed();
            self.shown.format.clear();
            (self.pic, self.words, self.cost, self.gaps, self.warned) = (None, None, 0, 0, false);
            if let Some(id) = song {
                let (pic, words) = self.pieces(id);
                (self.pic, self.words) = (Some(pic), Some(words));
                self.look_for_notes(id);
                if id != LAST {
                    self.shown.last = self.last(id);
                }
                let last = &self.shown.last;
                self.shown.format.push_str(&last.format);
                self.cost = last.cost;
                self.shared.set_reach((self.packed as u32 / last.kbps.max(8)).saturating_mul(8));
            } else {
                self.stuck.forget();
                self.shown.slips = None;
            }
        }
        let news = ft_text::lyrics::changes();
        if core::mem::replace(&mut self.written, news) != news {
            if let Some(id) = song {
                self.words = Some(self.pieces(id).1);
            }
        }
        if self.stuck.read(&mut self.shown.slips) {
            self.shown.repaint();
        }
        let words = self.words.as_ref().map(|w| w.key);
        if self.words_key.is_some() && self.words_key != words {
            (self.words_key, self.shown.words) = (None, None);
            self.shown.graphics = None;
        }
        self.large_cover();
    }
    /// What the next start wants to know about a song of the library
    fn last(&self, id: Id) -> Last {
        let s = self.shown.lib.song(id);
        Last {
            path: s.source(),
            mark: self.shown.lib.mark(id),
            part: s.part,
            title: s.title.into(),
            artist: s.artist.into(),
            album: self.shown.lib.album(s.album).name.into(),
            format: song::format(&s),
            ms: 0,
            len_ms: s.ms,
            gain: self.shown.gain(id),
            kbps: s.kbps as u32,
            cost: song::cost(s.codec, &files::ext(&s.path()), s.rate, s.channels, s.kbps as u32),
            cover: s.cover,
            lyrics: s.lyrics,
        }
    }
    /// Where the large cover of a song is, and its words
    fn pieces(&self, id: Id) -> (Piece, Piece) {
        let (path, address, part, cover, words, album): (Arc<str>, _, _, _, _, _) = if id == LAST {
            let l = &self.shown.last;
            (song::file(&l.path).into(), l.mark, l.part, l.cover, l.lyrics, None)
        } else {
            let s = self.shown.lib.song(id);
            (s.path().into(), self.shown.lib.mark(id), s.part, s.cover, s.lyrics, Some(s.album))
        };
        let own = self.shown.drawn.song(&self.shown.lib, &self.as_the_drawer_knows(id), address, album);
        let key = match album {
            _ if own.is_some() => own.as_ref().map_or(0, |o| o.1),
            Some(album) if cover.len == 0 => covers::key(&self.shown.lib, album),
            _ => covers::inside_key(address, cover),
        };
        // somebody may have written new ones since
        let words = (address ^ (ft_text::lyrics::changes() as u64) << 40, words);
        let source = if files::ext(&path) == "zip" {
            if id == LAST {
                self.shown.last.path.as_str().into()
            } else {
                self.shown.lib.song(id).source().into()
            }
        } else {
            path.clone()
        };
        let words = Piece { key: words.0, path: source, place: words.1, part, album, drawn: None, preview: false };
        (Piece { key, path, place: cover, part, album, drawn: own.map(|o| o.0), preview: false }, words)
    }
    /// A song in the words of the drawer
    fn as_the_drawer_knows(&self, id: Id) -> Song {
        let l = &self.shown.last;
        let (title, artist, ms, path) = match id {
            LAST => (&*l.title, &*l.artist, l.len_ms, l.part.is_none().then(|| song::file(&l.path).into())),
            _ => {
                let s = self.shown.lib.song(id);
                (s.title, s.artist, s.ms, s.part.is_none().then(|| s.path()))
            }
        };
        // of several songs in one file each has its own
        let path = path.unwrap_or_default();
        Song { path, title: title.into(), artist: artist.into(), seconds: ms / 1000 }
    }
    /// The sticky notes on this song are read behind everything else.
    fn look_for_notes(&mut self, id: Id) {
        let (song, now) = (self.as_the_drawer_knows(id), self.shown.status.date);
        let mut out = Vec::new();
        if self.stuck.look(&self.shown.drawn, (&song, now), &mut self.shown.slips, &mut out) {
            self.shown.repaint();
        }
        for i in out {
            if let Intent::Work(work) = i {
                self.shared.works.fetch_add(1, Relaxed);
                self.send(Order::Page(work));
            }
        }
    }
    /// Puts the large cover of the present song onto the picture chip as soon as it is there.
    fn large_cover(&mut self) {
        let key = self.pic.as_ref().map(|p| p.key);
        let chip = self.on_chip.as_ref().map(|c| c.0);
        if key.is_some() && chip != key {
            if let Some((key, Some(tiles))) = self.large.iter().find(|l| Some(l.0) == key) {
                let new = (*key, tiles.clone());
                if let Some((_, old)) = self.on_chip.replace(new) {
                    self.uploads.push(Upload { tex: Tex::COVER_OLD, what: Fill::Tiles(old) });
                }
                self.uploads.push(Upload { tex: Tex::COVER, what: Fill::Tiles(tiles.clone()) });
            }
        }
        let cover = self.on_chip.as_ref().filter(|c| Some(c.0) == key).map(|c| c.1.clone());
        if self.shown.cover.as_ref().map(Arc::as_ptr) != cover.as_ref().map(Arc::as_ptr) {
            self.shown.cover = cover;
            self.shown.repaint();
        }
        let next = self.next_pic.as_ref().map(|p| p.key);
        self.large.retain(|l| Some(l.0) == key || Some(l.0) == next);
    }
    /// Keeps the groups of pictures that are wanted, and others only as long as there is room.
    fn scene(&mut self, lit: bool) {
        self.next.groups.clear();
        self.next.soon.clear();
        self.next.sounds.clear();
        let Some(view) = self.view.as_ref().filter(|_| lit) else { return };
        let (mut all, now) = view.groups();
        let opening = all.first() == Some(&art::FACE);
        if opening && !self.shown.ready(art::FACE) {
            // its music begins with its first line, so nothing else is read before both are there
            all.truncate(1);
        }
        let there = |g: &u16| self.shown.groups.iter().any(|x| x.0 == *g);
        for (i, g) in all.iter().enumerate().filter(|(_, g)| !there(g) && !self.broken_groups.contains(g)) {
            (if i < now { &mut self.next.groups } else { &mut self.next.soon }).push(*g);
        }
        while self.shown.groups.iter().map(|g| g.1).sum::<usize>() > GROUPS && self.drop_group(&all) {}
        if opening || all.first() == Some(&art::ENCORE) {
            // another bank would end the music
            all.truncate(1);
        }
        let quiet = self.shown.setting(Setting::Clicks) == 0;
        let loud = |g: &u16| !quiet || *g == art::FACE;
        if all.iter().filter(|g| loud(g)).any(|g| !self.packs.iter().any(|p| p.group == *g)) {
            self.next.sounds.extend(all.iter().filter(|g| loud(g)));
            self.next.sounds.sort_unstable();
            self.next.sounds.dedup();
        }
    }
    /// Lets go of the oldest group that nobody wants. False: there is none.
    fn drop_group(&mut self, wanted: &[u16]) -> bool {
        let Some(i) = self.shown.groups.iter().position(|g| g.1 > 0 && !wanted.contains(&g.0)) else { return false };
        let group = self.shown.groups.remove(i).0;
        self.fresh.retain(|f| f.0 != group);
        self.dropped.push(group);
        true
    }

    // From and to the worker

    fn read_news(&mut self, now: u64) {
        while let Some(n) = self.news.take() {
            self.next.seen = self.next.seen.wrapping_add(1);
            self.learn(now, n);
        }
    }
    /// The screens begin before there is a single letter: the opening needs none.
    pub(crate) fn open(&mut self) {
        if self.view.is_some() {
            return;
        }
        if let Ok(mut view) = View::new(Vec::new()) {
            view.furnish(ft_table::page, Some(ft_table::drawer::new()));
            view.restore(&self.state.place);
            self.view = Some(view);
        }
    }
    fn learn(&mut self, now: u64, n: News) {
        match n {
            News::Font(font, data) => {
                self.open();
                if let Some(Err(e)) = self.view.as_mut().map(|v| v.font(font, data)) {
                    self.os.log(&format!("font {font:?}: {e}"));
                }
                if font == Font::Title {
                    self.shown.letters = true;
                    self.shown.repaint();
                }
            }
            News::More(font, head) => {
                if let Some(Err(e)) = self.view.as_mut().map(|v| v.more(font, &head)) {
                    self.os.log(&format!("more of font {font:?}: {e}"));
                }
                self.shown.repaint();
            }
            News::Letters(need, data) => {
                if let Some(v) = &mut self.view {
                    v.found(need, data);
                }
                self.shown.repaint();
            }
            News::Tongue(words) => {
                words::keep(words);
                self.shown.repaint();
            }
            News::Tongues(all) => {
                self.shown.tongues = all;
                self.shown.repaint();
            }
            News::Group(group, Some(file)) => {
                self.shown.groups.push((group, file.data.bytes().len()));
                self.fresh.push((group, file));
                self.shown.repaint();
            }
            News::Group(group, None) => {
                // counts as there, with nothing in it: a screen without some of its pictures, and not a dark one for ever
                self.broken_groups.push(group);
                self.shown.groups.push((group, 0));
                self.shown.changed();
            }
            News::Sounds(bank, packs) => {
                self.control.bank(bank);
                self.shown.music |= packs.iter().any(|p| p.group == art::FACE);
                self.shown.encore.sounds_ready = packs.iter().any(|p| p.group == art::ENCORE);
                self.packs = packs;
            }
            News::Pic(key, tiles) => self.large.push((key, tiles)),
            News::Preview(key, tiles) => {
                if self.preview.as_ref().is_some_and(|p| p.key == key) {
                    self.preview = None;
                    if let (Some((id, _)), Some(image)) = (self.browse, tiles) {
                        self.uploads.push(Upload { tex: Tex::TRACK, what: Fill::Tiles(image) });
                        self.shown.lifted = Some(id);
                        self.shown.repaint();
                    }
                }
            }
            News::Words(key, lines, graphics) => {
                if self.words.as_ref().is_some_and(|w| w.key == key) {
                    let news = lines.is_some()
                        || self.shown.words.is_some()
                        || graphics.is_some()
                        || self.shown.graphics.is_some();
                    self.shown.graphics = graphics;
                    (self.words_key, self.shown.words) = (Some(key), lines);
                    if news {
                        self.shown.repaint();
                    }
                }
            }
            News::Cover(album, look, tiles) => {
                self.shown.sleeves.put(album, look, tiles);
                self.shown.repaint();
            }
            News::Drawn(all, albums) => {
                self.forget_lifted();
                self.shown.drawn = all;
                albums.into_iter().for_each(|a| self.shown.sleeves.renew(a));
                self.pic = self.present.map(|id| self.pieces(id).0);
                self.next_pic = self.follow.map(|id| self.pieces(id).0);
                if let Some(id) = self.present {
                    self.look_for_notes(id);
                }
                self.shown.repaint();
            }
            News::Library(p) => self.library(now, p),
            News::Kept(mut notes) => {
                if !core::mem::replace(&mut self.shown.kept.0, true) {
                    notes.append(&mut self.shown.kept.1);
                }
                self.shown.kept.1 = notes;
            }
            News::Lists(lists, heard) => self.lists_come(*lists, heard),
            News::Listed(key, path) => self.list_lies(key, path),
            News::Stays(mark) => self.stays(mark),
            // nothing so far: the rows before stay until it is certain
            News::Found { hits, done: false, .. } if hits.is_empty() => {}
            News::Found { question, mut hits, counts, done } if question == self.question => {
                let m = &mut self.shown;
                if self.answered != question {
                    self.answered = question;
                    m.typed.clone_from(&self.asked);
                    m.seen.set(0);
                }
                // rows that were shown already stay where they are
                m.found.truncate(m.seen.get());
                m.found.retain(|h| hits.contains(h));
                hits.retain(|h| !m.found.contains(h));
                m.found.append(&mut hits);
                m.counts = counts;
                m.status.searching = !done;
                m.changed();
            }
            News::Found { .. } => {}
            News::Scan(progress) => self.shown.status.scan = progress,
            News::Card(true) => {
                if core::mem::take(&mut self.gone) {
                    self.order(Act::Follow(self.follow));
                }
                self.release(now, true);
                // pictures and letters that could not be read meanwhile are asked for again
                self.broken_groups.clear();
                self.shown.groups.retain(|g| g.1 > 0);
                if let Some(v) = &mut self.view {
                    v.retry();
                }
            }
            News::Card(false) => {
                self.shown.arrived();
                self.shown.kept.0 = true;
                let held = core::mem::take(&mut self.held);
                let dead = held.iter().any(|e| matches!(e, Event::Failed { id, .. } if *id == self.tag));
                if !core::mem::replace(&mut self.gone, true) || dead {
                    self.shown.say(Note::CardGone);
                }
                if dead {
                    self.dead = true;
                    self.ask(now, Ask::Pause);
                }
                // what is in hand is played; a next song that could not be read is tried again when its turn comes
                for e in held.into_iter().filter(|e| matches!(e, Event::Finished { .. })) {
                    self.event(now, e, false);
                }
            }
            News::Say(note) => self.shown.say(note),
            News::NoMemory => {
                self.shown.sleeves.halve();
                let wanted = self.view.as_ref().map_or(Vec::new(), |v| v.groups().0);
                while self.drop_group(&wanted) {}
            }
        }
    }
    /// A library: the first one, or one that was built anew.
    fn library(&mut self, now: u64, p: Box<Package>) {
        self.forget_lifted();
        let of = |map: &[Option<u32>], i: u32| map.get(i as usize).copied().flatten();
        let song = |id: Id| of(&p.songs, id);
        let all = |ids: &mut Vec<Id>| *ids = ids.iter().filter_map(|&id| song(id)).collect();
        let first = !core::mem::replace(&mut self.shown.loaded, true);
        let m = &mut self.shown;
        let was = core::mem::replace(&mut m.lib, p.lib);
        m.resume_list = p.resume_list;
        (m.heads, m.ms, m.left_out) = (p.heads, p.ms, p.left_out);
        m.status.left_out = m.left_out.iter().map(|l| l.1).sum();
        m.arrived();
        m.sleeves.renumber(p.sleeves, &|i| of(&p.albums, i));
        if p.anew {
            (m.stars, m.recent) = (p.stars, p.recent);
        } else {
            all(&mut m.stars);
            all(&mut m.recent);
            let mut known = crate::worker::room(m.lib.len(), false).unwrap_or_default();
            for id in p.songs.iter().flatten() {
                if let Some(k) = known.get_mut(*id as usize) {
                    *k = true;
                }
            }
            join(p.stars, &mut m.stars, &known);
            let late = join(p.recent, &mut m.recent, &known);
            m.recent.rotate_right(late);
        }
        // what was measured since the package was made is only here
        let old =
            core::mem::replace(&mut m.loud, crate::worker::room(m.lib.len(), Loud::default()).unwrap_or_default());
        let old = old.into_iter().enumerate().filter(|l| l.1 != Loud::default() && !p.anew);
        for (id, l) in p.loud.into_iter().chain(old.filter_map(|(i, l)| Some((song(i as Id)?, l)))) {
            if let Some(to) = m.loud.get_mut(id as usize) {
                *to = l;
            }
        }
        all(&mut m.broken);
        m.lists.all.iter_mut().for_each(|l| l.renumber(&was, &p.songs));
        all(&mut m.leaving);
        m.starred = crate::worker::room(m.lib.len(), false).unwrap_or_default();
        for &id in &m.stars {
            if let Some(s) = m.starred.get_mut(id as usize) {
                *s = true;
            }
        }
        m.found = core::mem::take(&mut m.found)
            .into_iter()
            .filter_map(|h| match h {
                Hit::Song(i) => song(i).map(Hit::Song),
                Hit::Album(i) => of(&p.albums, i).map(Hit::Album),
                Hit::Artist(i) => of(&p.artists, i).map(Hit::Artist),
            })
            .collect();
        m.changed();
        self.next.library += 1;
        self.present = None;
        if first {
            self.first_library(now, p.player, p.resume);
        } else {
            self.follow = self.follow.and_then(song);
            self.tags.renumber(&song);
            self.shown.player.renumber(now, &song, &mut self.acts);
            self.run();
            self.resume(now, p.resume);
            if let Some((mark, id)) = p.renamed {
                self.follow_lists(id);
                self.take_up(mark);
            }
            if p.anew {
                // another card: nobody there gets a name
                self.let_go.clone().into_iter().for_each(|mark| self.take_up(mark));
            }
        }
        let Some(view) = &mut self.view else { return };
        if first {
            // its numbers mean something only now
            view.restore(&self.state.place);
        } else {
            view.moved(&|k| {
                Some(match k {
                    Kind::Song(i) => Kind::Song(song(i)?),
                    Kind::Album(i) => Kind::Album(of(&p.albums, i)?),
                    Kind::Artist(i) => Kind::Artist(of(&p.artists, i)?),
                    Kind::Genre(i) => Kind::Genre(of(&p.genres, i)?),
                    Kind::Folder(i) => Kind::Folder(of(&p.folders, i)?),
                    other => other,
                })
            });
        }
    }
    /// What the DSi edition was playing lies ready, unless something else was chosen already.
    fn resume(&mut self, now: u64, resume: Option<(Vec<Id>, usize, u32)>) {
        if let Some((songs, row, ms)) = resume.filter(|_| self.shown.player.queue.is_empty()) {
            self.shown.player.queue.start(songs, row, Default::default());
            self.ask(now, Ask::Seek(ms));
            self.ask(now, Ask::Ready);
        }
    }
    /// The whole queue takes the place of the one song that was there until now.
    fn first_library(&mut self, now: u64, full: Option<Player>, resume: Option<(Vec<Id>, usize, u32)>) {
        let saved = Saved { data: core::mem::take(&mut self.state.queue) };
        let real = || Player::restore(&saved, &Real(&self.shown)).ok().filter(|p| p.queue.now().is_some());
        let full = full.or_else(real);
        let last = self.shown.lib.by_mark(self.shown.last.mark).filter(|_| self.shown.song().is_some());
        match full {
            Some(full) if last.is_some() && full.queue.now() == last => {
                self.tags.renumber(&|_| last);
                self.shown.player.widen(now, full.queue, &mut self.acts);
                self.run();
            }
            full => {
                // the song is gone, or nothing was ever played here
                let loaded = full.unwrap_or_else(|| Player::new(Queue::new(now as u32)));
                let on = self.shown.player.replace_at_start(now, loaded);
                self.apply(Setting::LidKeys);
                self.control.stop();
                self.held.clear();
                (self.may_sleep, self.began, self.follow) = (true, false, None);
                self.fact(now, Fact::Lid(self.lid));
                self.fact(now, Fact::Plug(self.shown.status.plug));
                self.ask(now, if on { Ask::Resume } else { Ask::Ready });
                self.resume(now, resume);
            }
        }
        self.release(now, false);
        for i in core::mem::take(&mut self.early) {
            match (i, last) {
                (Intent::Star(LAST, on), Some(id)) => self.obey(now, Intent::Star(id, on)),
                (i, _) => self.obey(now, i),
            }
        }
    }
    /// Gives the state of everything to the worker, to be written when there is time.
    fn save(&mut self) {
        self.save_state(false);
    }
    fn save_state(&mut self, closing: bool) {
        self.save_at = None;
        self.look();
        self.state.settings.clone_from(&self.shown.settings);
        self.state.clocks = self.shown.clocks.write();
        if self.shown.loaded {
            self.state.queue = self.shown.player.save(&Real(&self.shown)).data;
        }
        self.state.last = self.shown.player.place().map(|(_, ms)| Last { ms, ..self.shown.last.clone() });
        if let Some(view) = self.view.as_ref().filter(|_| self.shown.loaded) {
            self.state.place = view.save();
        }
        self.late.retain(|o| !matches!(o, Order::Save(_)));
        if closing {
            let keys: Vec<_> = self.shown.lists.all.iter().filter(|l| l.key != 0).map(|l| (l.key, l.mark)).collect();
            if !keys.is_empty() {
                let last = crate::trade::FinalSave { state: self.state.clone(), keys };
                return self.send(Order::AfterLists(Box::new(last)));
            }
        }
        self.send(Order::Save(self.state.write()));
    }
    pub(crate) fn send(&mut self, o: Order) {
        self.late.push_back(o);
        self.hand_over();
    }
    fn hand_over(&mut self) {
        let any = !self.late.is_empty();
        while let Some(o) = self.late.pop_front() {
            if let Err(o) = self.orders.put(o) {
                self.late.push_front(o);
                break;
            }
        }
        if any {
            self.os.wake_worker();
        }
    }
    fn forget_lifted(&mut self) {
        self.preview = None;
        self.browse = None;
        self.shown.lifted = None;
    }
    fn browse(&mut self, now: u64, lit: bool) -> u32 {
        let id =
            self.view.as_ref().filter(|_| lit).and_then(View::lifted).filter(|i| (*i as usize) < self.shown.lib.len());
        if self.browse.map(|b| b.0) != id {
            self.forget_lifted();
            self.browse = id.map(|i| (i, now.saturating_add(220)));
        }
        let Some((i, due)) = self.browse else { return u32::MAX };
        if due == u64::MAX {
            return u32::MAX;
        }
        if due > now {
            return (due - now) as u32;
        }
        self.browse = Some((i, u64::MAX));
        let mut p = self.pieces(i).0;
        // Folder-only art is already on the album. An album choice is also already there.
        let lib = &self.shown.lib;
        let choices = &self.shown.drawn.choices;
        if (p.place.len == 0 && p.drawn.is_none())
            || (choices.get(false, lib.mark(i)).is_none()
                && p.album.is_some_and(|a| choices.get(true, lib.album(a).mark).is_some()))
        {
            return u32::MAX;
        }
        // This job goes behind the playing and upcoming tracks, and never populates their caches.
        p.preview = true;
        p.key ^= 0x4341_5345_3132_3821;
        p.album = None;
        self.preview = Some(p);
        u32::MAX
    }
    /// Tells the worker what the screens need. Returns milliseconds until this wants to be called again.
    fn want(&mut self, lit: bool) -> u32 {
        let next = &mut self.next;
        next.covers.clear();
        if self.shown.sleeves.place(&self.wanted, &mut self.uploads, &mut next.covers) {
            self.shown.repaint();
        }
        let language = self.shown.language();
        ft_text::charset::reads_korean(language == ft_text::tongue::KOREAN as i32 + 1);
        next.language = if words::is_missing(language) { language } else { 0 };
        next.letters = self.view.as_ref().filter(|_| lit).map_or(Vec::new(), |v| v.missing());
        next.pics.clear();
        let known =
            |key: u64| self.on_chip.as_ref().is_some_and(|c| c.0 == key) || self.large.iter().any(|l| l.0 == key);
        let pics = [self.pic.as_ref(), self.next_pic.as_ref().filter(|_| lit)];
        next.pics.extend(pics.into_iter().flatten().filter(|p| !known(p.key)).cloned());
        if let Some(p) = self.preview.as_ref().filter(|_| lit) {
            next.pics.push(p.clone());
        }
        next.words = self.words.clone().filter(|w| lit && self.words_key != Some(w.key));
        if *next != self.wants {
            if !self.shared.want(next) {
                return 2;
            }
            self.wants.clone_from(next);
            self.os.wake_worker();
        }
        u32::MAX
    }
}
#[cfg(test)]
impl Ui {
    pub fn shown(&self) -> &Shown {
        &self.shown
    }
    pub fn view_mut(&mut self) -> Option<&mut View> {
        self.view.as_mut()
    }
    pub fn no_memory(&mut self) {
        self.learn(0, News::NoMemory);
    }
    pub fn os(&self) -> &dyn Os {
        &*self.os
    }
    /// There are answers to this question.
    pub fn answers(&self, text: &str) -> bool {
        self.shown.typed == text && self.answered == self.question
    }
    pub fn engine_now(&self) -> ft_engine::Now {
        self.control.now()
    }
}
/// The newest 14 ms as `Model::wave` wants them. They begin where the wave goes up through 0, so that a note stands still in
/// the picture.
fn pictured(heard: &[Frame]) -> [[u8; WAVE]; 2] {
    const STEP: usize = 5;
    let last = heard.len().saturating_sub(WAVE * STEP);
    let sum = |i: usize| heard[i][0] + heard[i][1];
    let from = (1..=last).rev().find(|&i| i < heard.len() && sum(i - 1) < 0.0 && sum(i) >= 0.0).unwrap_or(last);
    [0, 1].map(|side| {
        core::array::from_fn(|i| {
            let v = heard.get(from + i * STEP).map_or(0.0, |f| f[side]);
            (128.0 + 127.0 * v.clamp(-1.0, 1.0)) as u8
        })
    })
}
