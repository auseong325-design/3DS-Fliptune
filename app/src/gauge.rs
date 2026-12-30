// SPDX-License-Identifier: GPL-3.0-only
//! What the console really does, in numbers. No bench and no emulator can tell that, so the player measures itself while it is
//! used, and keeps one page for each run in `/3ds/Fliptune/measured.log`: how long the start took, how soon a button is answered,
//! what each screen costs, how fast the card is, how much of its time a decoder needs. No names of songs, no folders.
use crate::sys::{self, TICKS};
use crate::{crew, film, lights, look::LOOK, os, out};
use alloc::{string::String, vec::Vec};
use core::fmt::Write;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use ft_base::spent::{self, PARTS};
use ft_base::Date;
use ft_view::model::Playing;

/// Times are summed in units of 2^10 ticks, 3.8 microseconds: that lasts for four hours of work.
const UNIT: u32 = 10;
fn us(units: u32) -> u64 {
    sys::us(u64::from(units) << UNIT)
}

// ---------------------------------------------------------------- from every thread
/// What is asked of the card
#[derive(Clone, Copy)]
pub enum Call {
    Open,
    Read,
    Write,
    Folder,
    /// New names and sizes, removing
    Change,
    /// The files inside the program: of a .3dsx they lie on the card as well
    Own,
}
struct Calls {
    n: AtomicU32,
    sum: AtomicU32,
    most: AtomicU32,
    /// In units of 16 bytes
    size: AtomicU32,
}
static CALLS: [Calls; 6] = [const {
    Calls { n: AtomicU32::new(0), sum: AtomicU32::new(0), most: AtomicU32::new(0), size: AtomicU32::new(0) }
}; 6];
/// Does it and remembers how long it took.
pub fn timed<T>(what: Call, bytes: usize, f: impl FnOnce() -> T) -> T {
    let since = Since::now();
    let done = f();
    let [units, mine] = since.past(crew::WORKER_CORE.load(Relaxed));
    if WORKER.load(Relaxed) == sys::mark() && !film::runs() {
        STEPS[3].fetch_add(mine, Relaxed);
    }
    let c = &CALLS[what as usize];
    c.n.fetch_add(1, Relaxed);
    c.sum.fetch_add(units, Relaxed);
    c.most.fetch_max(units, Relaxed);
    c.size.fetch_add(bytes as u32 >> 4, Relaxed);
    done
}
/// The steps of the decoder: their time, and the frames of the output that came of them
static COOKED: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// What the thread of the sound and that of the decoder have needed themselves, in units
static SOUND: AtomicU32 = AtomicU32::new(0);
static DECODER: AtomicU32 = AtomicU32::new(0);
/// What the decoder has needed while it went before the pictures
static AHEAD: AtomicU32 = AtomicU32::new(0);
/// The thread of the sound makes its next pieces.
pub fn fills<T>(f: impl FnOnce() -> T) -> T {
    let t = sys::tick();
    let done = f();
    SOUND.fetch_add((sys::tick().wrapping_sub(t) >> UNIT) as u32, Relaxed);
    done
}
/// A moment, for the time that a thread of low rank has had for itself since then
struct Since {
    tick: u64,
    day: u32,
    main: u32,
    others: [u32; 2],
}
impl Since {
    fn now() -> Since {
        let others = [&SOUND, &DECODER].map(|n| n.load(Relaxed));
        Since { tick: sys::tick(), day: os::day(), main: sys::worked(), others }
    }
    /// How long ago that was, and without what those before it on the core `core` have needed meanwhile, both in units. A call
    /// in which the console slept counts for nothing: one such interval lasted 231 seconds.
    fn past(&self, core: i32) -> [u32; 2] {
        if os::slept(self.day) {
            return [0; 2];
        }
        let now = Since::now();
        let all = (now.tick.wrapping_sub(self.tick) >> UNIT) as u32;
        let [sound, decoder] = [0, 1].map(|i| now.others[i].wrapping_sub(self.others[i]));
        let main = now.main.wrapping_sub(self.main) >> (UNIT - sys::WORKED);
        let others = match core {
            0 => sound + main + decoder,
            2 => decoder,
            _ => 0,
        };
        [all, all.saturating_sub(others)]
    }
}
/// The worker: its thread, and of its steps how many, how long, how long without the others, how much of that the
/// card, the longest one and the longest without others and card
static WORKER: AtomicU32 = AtomicU32::new(0);
static STEPS: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];
/// One step of the worker. While a film runs it does not count, because nobody writes down what that one needs.
pub fn works<T>(f: impl FnOnce() -> T) -> T {
    if WORKER.load(Relaxed) == 0 {
        WORKER.store(sys::mark(), Relaxed);
    }
    let [steps, sum, own, card, most, longest] = &STEPS;
    let (since, asked) = (Since::now(), card.load(Relaxed));
    let done = f();
    if !film::runs() {
        let [all, mine] = since.past(crew::WORKER_CORE.load(Relaxed));
        steps.fetch_add(1, Relaxed);
        sum.fetch_add(all, Relaxed);
        own.fetch_add(mine, Relaxed);
        most.fetch_max(all, Relaxed);
        longest.fetch_max(mine.saturating_sub(card.load(Relaxed).wrapping_sub(asked)), Relaxed);
    }
    done
}
/// How often music that is heard ran short, so that the decoder went before the pictures
pub static SHORT: AtomicU32 = AtomicU32::new(0);
/// One step of the decoder, which answers how many frames it has made. `alone`: on a core without the main thread. If not, what
/// that one does meanwhile is no time of the decoder. While it goes before the pictures nobody could tell them apart, and the
/// step does not count.
pub fn cooks<T>(alone: bool, short: impl Fn() -> bool, f: impl FnOnce() -> (T, u32)) -> T {
    let (t, others, before) = (sys::tick(), sys::worked(), !alone && short());
    let (done, frames) = f();
    let all = sys::tick().wrapping_sub(t);
    let others = if alone { 0 } else { u64::from(sys::worked().wrapping_sub(others)) << sys::WORKED };
    DECODER.fetch_add((all.saturating_sub(others) >> UNIT) as u32, Relaxed);
    if before {
        AHEAD.fetch_add((all >> UNIT) as u32, Relaxed);
    } else if alone || !short() {
        COOKED[0].fetch_add((all.saturating_sub(others) >> UNIT) as u32, Relaxed);
        COOKED[1].fetch_add(frames, Relaxed);
    }
    done
}

// ---------------------------------------------------------------- the main thread
/// How many, how long together, how long at most, in microseconds or milliseconds
#[derive(Clone, Copy, Default)]
struct Times {
    n: u32,
    sum: u32,
    most: u32,
}
impl Times {
    fn add(&mut self, t: u32) {
        self.n += 1;
        self.sum = self.sum.saturating_add(t);
        self.most = self.most.max(t);
    }
    fn mean(&self) -> u32 {
        self.sum / self.n.max(1)
    }
}
/// How soon buttons and pen are answered: how many of them in each 4 ms
struct Answers {
    n: [u16; 64],
    most: u32,
}
impl Answers {
    const NEW: Answers = Answers { n: [0; 64], most: 0 };
    fn add(&mut self, ms: u32) {
        let n = &mut self.n[(ms as usize / 4).min(63)];
        *n = n.saturating_add(1);
        self.most = self.most.max(ms);
    }
    fn all(&self) -> u32 {
        self.n.iter().map(|&n| u32::from(n)).sum()
    }
    /// So many of a hundred were answered within this time.
    fn within(&self, percent: u32) -> u32 {
        let (want, mut have) = ((self.all() * percent).div_ceil(100), 0);
        let at = self.n.iter().position(|&n| {
            have += u32::from(n);
            have >= want
        });
        at.map_or(0, |i| (4 * i as u32 + 4).min(self.most))
    }
}
/// One screen in one theme, flat or deep
struct Screen {
    key: Key,
    main: Times,
    chip: Times,
    /// Pictures of the screen that went by without a new one although something moved
    late: u32,
    longest: Longest,
}
/// The longest step of a screen: how many pictures after it came up, and what it was spent on in units of `sys::worked`, with
/// what the sound and the decoder took of it in units of `UNIT`
#[derive(Clone, Copy, Default)]
struct Longest {
    nth: u32,
    parts: [u32; PARTS],
    others: [u32; 2],
}
impl Longest {
    /// `1st picture: files 7.4, upper 5.2`: the largest first, without what is nothing beside them
    fn write(&self, t: &mut String) -> core::fmt::Result {
        write!(t, "picture {}:", self.nth)?;
        let mut left = self.parts.map(|n| sys::us(u64::from(n) << sys::WORKED) as u32);
        for i in 0..SHOWN {
            let Some((k, &us)) = left.iter().enumerate().max_by_key(|p| p.1).filter(|p| *p.1 >= 300) else { break };
            write!(t, "{} {} {}.{}", if i > 0 { "," } else { "" }, spent::NAMES[k], us / 1000, us % 1000 / 100)?;
            left[k] = 0;
        }
        let all: u64 = self.parts.iter().map(|&n| sys::us(u64::from(n) << sys::WORKED)).sum();
        for (n, name) in self.others.iter().zip(["sound", "decoder"]) {
            let us = us(*n);
            // more than the step itself: a piece of the sound that began long before it and had to wait
            if (300..=all).contains(&us) {
                write!(t, "; of it the {name} {}.{}", us / 1000, us % 1000 / 100)?;
            }
        }
        Ok(())
    }
}
fn went() -> [u32; 2] {
    [&SOUND, &AHEAD].map(|n| n.load(Relaxed))
}
/// So many parts of the longest step are told.
const SHOWN: usize = 6;
/// Theme, page, thing out of the drawer, deep
pub type Key = (u8, u8, Option<u8>, bool);
const PAGES: [&str; 9] = ["play", "lists", "queue", "search", "drawer", "settings", "lyrics", "equalizer", "wheel"];
const SCREENS: usize = 40;

/// What was played of one kind
struct Kind {
    name: [u8; 12],
    ms: u32,
    /// As `COOKED`
    cooked: [u32; 2],
}
const KINDS: usize = 16;

pub struct Gauge {
    began: Date,
    /// Of the output
    hz: u32,
    /// Milliseconds after the start: first picture, first songs, first sound
    first: [Option<u32>; 3],
    songs: u32,
    /// The card is being looked through since then; and how long that took.
    reads: Option<u64>,
    read: Times,
    screens: Vec<Screen>,
    /// citro3d reports the preceding queue during the next frame. Screen indices never move.
    submitted: Option<usize>,
    /// The last picture, if the next one was wanted at once: microseconds
    last: Option<u64>,
    /// `sys::worked` before this round
    worked: u32,
    /// What the last pictures were of, and how many there have been of it
    at: (Key, u32),
    /// What the sound and the decoder had needed when this step began
    others: [u32; 2],
    step: Longest,
    /// In builds with checks every step that was longer than half a picture, with its time
    #[cfg(all(debug_assertions, not(test)))]
    long: Vec<(Key, u32, Longest)>,
    /// The last look at the hands. A button or the pen that was not down then is, and no picture has shown it yet.
    looked: u64,
    pressed: Option<u64>,
    /// While the card is not being read, and while it is
    answers: [Answers; 2],
    /// A song was asked for and is not heard yet.
    asked: Option<u64>,
    heard: Times,
    kinds: Vec<Kind>,
    cooked: [u32; 2],
    shown: u64,
    /// Milliseconds with light, in the dark, with the lid closed
    spent: [u32; 3],
    /// Time playing in ms and output gaps while shut. The first sample after closing sets the baseline.
    listening: u32,
    closed_gaps: u32,
    last_closed: Option<u32>,
    fast: u32,
    battery: Vec<(u32, u8, bool)>,
    homes: Times,
    /// For each toy: what the sensor of the tilt said when it was taken out, and when the console first leaned far to one side
    leans: Vec<(u8, [i16; 3], Option<[i16; 3]>)>,
    /// When the next page is due, milliseconds
    due: u64,
}
/// What the main thread sees in one round
pub struct Round<'a> {
    pub playing: Playing,
    /// `FLAC 24/96`
    pub format: &'a str,
    pub songs: u32,
    /// The card is being looked through.
    pub reading: bool,
    pub lit: bool,
    pub lid: bool,
    /// The New ones run at three times the ordinary clock.
    pub fast: bool,
}
/// What the console says about the whole run
#[derive(Default)]
pub struct Facts {
    pub is_new: bool,
    pub installed: bool,
    /// Least free memory, ordinary and that of the chips
    pub least: [u32; 2],
    pub core: i32,
    pub lights: lights::Tally,
}
impl Gauge {
    pub fn new(began: Date, hz: u32) -> Gauge {
        Gauge {
            began,
            hz,
            first: [None; 3],
            songs: 0,
            reads: None,
            read: Times::default(),
            screens: Vec::new(),
            submitted: None,
            last: None,
            worked: 0,
            at: ((0, 0, None, false), 0),
            others: [0; 2],
            step: Longest::default(),
            #[cfg(all(debug_assertions, not(test)))]
            long: Vec::new(),
            looked: 0,
            pressed: None,
            answers: [Answers::NEW; 2],
            asked: None,
            heard: Times::default(),
            kinds: Vec::new(),
            cooked: [0; 2],
            shown: 0,
            spent: [0; 3],
            listening: 0,
            closed_gaps: 0,
            last_closed: None,
            fast: 0,
            battery: Vec::new(),
            homes: Times::default(),
            leans: Vec::new(),
            due: 20_000,
        }
    }
    fn first(&mut self, what: usize, now: u64) {
        self.first[what].get_or_insert((now / 1000) as u32);
    }
    /// In every round, after the look at the hands. `worked`: the work of the main thread up to its last wait.
    pub fn hands(&mut self, pressed: bool, worked: u32, now: u64) {
        if pressed {
            // it may have come right after the last look
            self.pressed.get_or_insert(self.looked);
        }
        (self.looked, self.worked) = (now, worked);
    }
    fn listen(&mut self, r: &Round, ms: u32, gaps: u32) {
        self.spent[if r.lid { 2 } else { !r.lit as usize }] += ms;
        if let Some(was) = self.last_closed {
            self.closed_gaps = self.closed_gaps.wrapping_add(gaps.wrapping_sub(was));
        }
        self.last_closed = r.lid.then_some(gaps);
        if r.lid && r.playing == Playing::Yes {
            self.listening = self.listening.saturating_add(ms);
        }
    }
    /// In every round that thinks, before the picture. All times in microseconds.
    pub fn round(&mut self, r: &Round, now: u64) {
        let ms = ((now - self.shown) / 1000) as u32;
        // the rest of a millisecond is not lost
        self.shown += u64::from(ms) * 1000;
        self.listen(r, ms, LOOK.gaps.load(Relaxed));
        self.fast += if r.fast { ms } else { 0 };
        if r.songs > 0 {
            self.songs = r.songs;
            self.first(1, now);
        }
        if r.reading {
            self.reads.get_or_insert(now);
        } else if let Some(t) = self.reads.take() {
            self.read.add(((now - t) / 1000) as u32);
        }
        match r.playing {
            Playing::Loading => {
                self.asked.get_or_insert(now);
            }
            Playing::Yes => {
                self.first(2, now);
                if let Some(t) = self.asked.take() {
                    self.heard.add(((now - t) / 1000) as u32);
                }
            }
            _ => self.asked = None,
        }
        let cooked = COOKED.each_ref().map(|n| n.load(Relaxed));
        let new = [0, 1].map(|i| cooked[i].wrapping_sub(self.cooked[i]));
        self.cooked = cooked;
        if r.playing == Playing::Yes {
            if let Some(k) = kind(&mut self.kinds, r.format) {
                k.ms += ms;
                k.cooked = [0, 1].map(|i| k.cooked[i].wrapping_add(new[i]));
            }
        }
    }
    /// The main thread has slept and begins a new step.
    pub fn starts(&mut self) {
        spent::take();
        self.others = went();
    }
    /// The picture is made, and what is left of the step is waiting for the screens.
    pub fn waits(&mut self) {
        let (was, now) = (self.others, went());
        self.step = Longest { nth: 0, parts: spent::take(), others: [0, 1].map(|i| now[i].wrapping_sub(was[i])) };
    }
    /// The screens begin to show the picture of this round. `on`: the next one is wanted at once.
    pub fn picture(&mut self, key: Key, chip: u32, worked: u32, reading: bool, on: bool, now: u64) {
        self.at = (key, if self.at.0 == key { self.at.1 + 1 } else { 1 });
        if self.first[0].is_none() {
            // what the main thread did before belongs to the start
            self.worked = worked;
        }
        self.first(0, now);
        if let Some(t) = self.pressed.take() {
            self.answers[reading as usize].add(((now - t) / 1000) as u32);
        }
        let since = self.last.map_or(0, |t| now - t);
        self.last = on.then_some(now);
        let main = sys::us(u64::from(worked.wrapping_sub(self.worked)) << sys::WORKED) as u32;
        #[cfg(all(debug_assertions, not(test)))]
        if main > 8_000 && self.long.len() < 200 {
            self.long.push((key, main, Longest { nth: self.at.1, ..self.step }));
        }
        let at = self.screens.iter().position(|s| s.key == key).or_else(|| {
            let room = self.screens.len() < SCREENS && self.screens.try_reserve(1).is_ok();
            room.then(|| {
                self.screens.push(Screen {
                    key,
                    main: Times::default(),
                    chip: Times::default(),
                    late: 0,
                    longest: Longest::default(),
                })
            })?;
            Some(self.screens.len() - 1)
        });
        if let Some(i) = core::mem::replace(&mut self.submitted, at) {
            self.screens[i].chip.add(chip);
        }
        let Some(s) = at.map(|i| &mut self.screens[i]) else { return };
        if main > s.main.most {
            s.longest = Longest { nth: self.at.1, ..self.step };
        }
        s.main.add(main);
        // longer than a tenth of a second is a pause and no picture that came late
        if since < 100_000 {
            s.late += ((since as u32 + 8_000) / 16_715).saturating_sub(1);
        }
        self.starts();
    }
    /// This round had no picture.
    pub fn nothing(&mut self, retry: bool) {
        // gfx_begin can end an empty queue before asking for a retry. Its time has no page.
        if retry {
            self.submitted = None;
        }
        (self.last, self.pressed) = (None, None);
    }
    /// Somebody else had the console.
    pub fn back(&mut self, worked: u32, now: u64) {
        self.nothing(false);
        (self.looked, self.worked) = (now, worked);
    }
    pub fn battery(&mut self, (level, charging): (u8, bool), now: u64) {
        let news = self.battery.last().is_none_or(|b| (b.1, b.2) != (level, charging));
        if news && self.battery.len() < 24 && self.battery.try_reserve(1).is_ok() {
            self.battery.push(((now / 60_000_000) as u32, level, charging));
        }
    }
    /// Time from the HOME hook to handing over audio and the displays.
    pub fn home(&mut self, us: u64) {
        self.homes.add((us / 1000) as u32);
    }
    /// The raw numbers of a toy in the hand, and how far to the right that is
    pub fn lean(&mut self, toy: u8, raw: [i16; 3], right: f32) {
        if raw == [0; 3] {
            return;
        }
        if let Some(l) = self.leans.iter_mut().find(|l| l.0 == toy) {
            if l.2.is_none() && right.abs() > 0.6 {
                l.2 = Some(raw);
            }
        } else if self.leans.len() < 16 && self.leans.try_reserve(1).is_ok() {
            self.leans.push((toy, raw, None));
        }
    }
    /// Is it time for a new page? Often in the first minutes, because a check is short.
    pub fn due(&mut self, now: u64) -> bool {
        let ms = now / 1000;
        let due = ms >= self.due;
        if due {
            self.due = ms + if ms < 600_000 { 60_000 } else { 300_000 };
        }
        due
    }
    /// The page about this run
    pub fn page(&self, f: &Facts, now: u64) -> String {
        let mut t = String::new();
        // Writing into a String does not fail; without memory there is no page.
        if t.try_reserve(8192).is_ok() {
            _ = self.write(&mut t, f, now);
        }
        t
    }
    fn write(&self, t: &mut String, f: &Facts, now: u64) -> core::fmt::Result {
        let d = self.began;
        write!(t, "== {}-{:02}-{:02} {:02}:{:02} ", d.year, d.month, d.day, d.hour, d.min)?;
        write!(t, "{} {}, ", os::Build, if f.installed { "cia" } else { "3dsx" })?;
        writeln!(t, "{} console, {} s", if f.is_new { "New" } else { "old" }, now / 1_000_000)?;
        write!(t, "start, ms:")?;
        for (name, at) in ["first picture", "first songs", "first sound"].iter().zip(self.first) {
            match at {
                Some(ms) => write!(t, " {name} {ms},")?,
                None => write!(t, " {name} -,")?,
            }
        }
        let read = &self.read;
        writeln!(
            t,
            " {} songs; card looked through {} times in {}, at most {}",
            self.songs,
            read.n,
            read.mean(),
            read.most
        )?;
        writeln!(
            t,
            "a chosen song is heard after: {} ms, at most {} ({} times)",
            self.heard.mean(),
            self.heard.most,
            self.heard.n
        )?;
        for (a, when) in self.answers.iter().zip(["", " while the card is read"]) {
            if a.all() > 0 {
                let (half, most) = (a.within(50), a.within(95));
                writeln!(
                    t,
                    "buttons and pen{when}: {half} ms, 95 of 100 within {most}, at most {} ({} times)",
                    a.most,
                    a.all()
                )?;
            }
        }
        for s in self.screens.iter().filter(|s| s.main.n >= 20) {
            let (theme, page, thing, deep) = s.key;
            write!(t, "theme {theme} {}", PAGES.get(page as usize).unwrap_or(&"?"))?;
            if let Some(n) = thing {
                write!(t, " {n}")?;
            }
            let ms = |us: u32| (us / 1000, us % 1000 / 100);
            let [(a, b), (c, d), (e, f), (g, h)] = [s.main.mean(), s.main.most, s.chip.mean(), s.chip.most].map(ms);
            let deep = if deep { " 3D" } else { "" };
            write!(
                t,
                "{deep}: {} pictures, main {a}.{b}/{c}.{d} ms, chip {e}.{f}/{g}.{h} ms, late {}; longest, ",
                s.main.n, s.late
            )?;
            s.longest.write(t)?;
            writeln!(t)?;
        }
        for (toy, [x, y, z], leaned) in &self.leans {
            write!(t, "tilt, toy {toy}: {x} {y} {z}")?;
            if let Some([x, y, z]) = leaned {
                write!(t, ", first to one side {x} {y} {z}")?;
            }
            writeln!(t)?;
        }
        let n = |n: &AtomicU32| n.load(Relaxed);
        write!(t, "sound: gaps {}, ran short {}, ", n(&LOOK.gaps), n(&SHORT))?;
        writeln!(t, "pieces missed {}, opened again {}, dsp {} ms", n(&out::DRY), n(&out::AGAIN), n(&out::LONGEST))?;
        for k in &self.kinds {
            let name = core::str::from_utf8(&k.name).unwrap_or("?").trim_end_matches('\0');
            write!(t, "{name}: {} s", k.ms / 1000)?;
            // of the time that these frames take to be heard
            let whole = (u64::from(k.cooked[1]) * TICKS / u64::from(self.hz)) >> UNIT;
            if let Some(part) = (u64::from(k.cooked[0]) * 100).checked_div(whole) {
                write!(t, ", decoder {part} %")?;
            }
            writeln!(t)?;
        }
        for (c, name) in CALLS.iter().zip(["open", "read", "write", "folders", "names", "own files"]) {
            let (all, sum) = (n(&c.n), us(n(&c.sum)));
            let Some(mean) = sum.checked_div(all.into()) else { continue };
            write!(t, "card, {name}: {all} times, {}.{:02} ms", mean / 1000, mean % 1000 / 10)?;
            write!(t, ", at most {}", us(n(&c.most)) / 1000)?;
            let kb = n(&c.size) >> 6;
            if kb > 0 {
                write!(t, ", {kb} KB, {} KB/s", u64::from(kb) * 1_000_000 / sum.max(1))?;
            }
            writeln!(t)?;
        }
        let refused = sys::kept_old();
        if refused != 0 {
            writeln!(t, "cache: gsp refused {refused} times")?;
        }
        let clashes = crate::eye::clashes();
        if clashes != 0 {
            writeln!(t, "camera and film: Y2R busy {clashes} times")?;
        }
        if crate::eye::shutdown_timed_out() {
            writeln!(t, "camera: worker did not finish on close")?;
        }
        let eye = crate::eye::story();
        if eye != Default::default() {
            writeln!(
                t,
                "camera: stopped {} times, at rest after at most {} ms, one more picture for that {} times, {} times not; \
                 pictures lost {}, late {}; stop {:08x}, busy {:08x}",
                eye.stops, eye.longest, eye.again, eye.restless, eye.lost, eye.late, eye.said, eye.answer
            )?;
            if eye.cache != 0 {
                writeln!(t, "camera cache: {:08x}", eye.cache)?;
            }
            let [once, apart, finder, none] = eye.shots;
            if once + apart + finder + none > 0 {
                writeln!(
                    t,
                    "photographs: {once} at once, {apart} one eye after the other, {finder} from the finder, {none} not; \
                     the longest {} ms",
                    eye.shot
                )?;
            }
        }
        if let Some([quiet, loud, low]) = crate::ear::levels() {
            writeln!(t, "microphone: quiet {quiet}, loud {loud}, of it low {low}")?;
        }
        let [least, chips] = f.least.map(|b| b >> 10);
        writeln!(t, "memory: at least {least} KB free, {chips} KB for the chips")?;
        let [all, own, card, most, longest] = [1, 2, 3, 4, 5].map(|i| us(n(&STEPS[i])) / 1000);
        writeln!(
            t,
            "worker on core {}: {} steps, {all} ms; others went before it {}, the card {card}, itself {}; longest {most}, itself {longest}",
            f.core,
            n(&STEPS[0]),
            all.saturating_sub(own),
            own.saturating_sub(card)
        )?;
        #[cfg(target_os = "horizon")]
        {
            let [n, linked, home, lid, network, tls, other] = crate::pc::counts();
            if n > 0 {
                writeln!(t, "PC link: {n} requests, {linked} connected; ended: HOME {home}, lid {lid}, network {network}, TLS {tls}, other {other}")?;
                let detail = crate::pc::network_failure();
                if detail != 0 {
                    writeln!(t, "PC link: last network stage {} code {}", detail >> 16, detail as i16)?;
                }
            }
        }
        if self.spent[2] != 0 {
            writeln!(t, "under the lid: playing {} ms, gaps {}", self.listening, self.closed_gaps)?;
        }
        let [lit, dark, lid] = self.spent.map(|ms| ms / 60_000);
        if f.is_new {
            writeln!(t, "the faster clock: {} s", self.fast / 1000)?;
        }
        write!(
            t,
            "minutes: lit {lit}, dark {dark}, closed {lid}; HOME {} times, {} ms at most; battery",
            self.homes.n, self.homes.most
        )?;
        for (min, level, charging) in &self.battery {
            write!(t, " {min}:{level}{}", if *charging { "+" } else { "" })?;
        }
        writeln!(t)?;
        let l = &f.lights;
        write!(
            t,
            "lights: changed {} times, seen after {} ms, at most {}; ordered again {} times, refused {}, \
             went out by themselves {}, came on {}; ",
            l.changes,
            l.sum / l.changes.max(1),
            l.most,
            l.again,
            l.refused.0,
            l.fell[0],
            l.fell[1]
        )?;
        match l.said {
            Some((s, why)) => writeln!(t, "the console says {s:02x} ({why:x})")?,
            None => writeln!(t, "the console says nothing")?,
        }
        writeln!(
            t,
            "LCD: request {:08x}, reply {:08x}, result {:08x}, missing {}, unverified {}, errors {}, full wake {}",
            l.query.request, l.query.reply, l.query.result, l.missing, l.unverified, l.errors, l.whole
        )?;
        film::told(t)?;
        #[cfg(all(debug_assertions, not(test)))]
        for ((theme, page, thing, _), us, step) in &self.long {
            write!(
                t,
                "long step, theme {theme} page {page} {}: {}.{} ms, ",
                thing.unwrap_or(0),
                us / 1000,
                us % 1000 / 100
            )?;
            step.write(t)?;
            writeln!(t)?;
        }
        writeln!(t)
    }
}
fn kind<'a>(kinds: &'a mut Vec<Kind>, format: &str) -> Option<&'a mut Kind> {
    // what was squeezed has a number for each file, what was not has the few that make the work
    let word = if format.contains('/') { format } else { format.split(' ').next()? }.as_bytes();
    if word.is_empty() {
        return None;
    }
    let mut name = [0; 12];
    let n = word.len().min(name.len());
    name[..n].copy_from_slice(&word[..n]);
    if let Some(i) = kinds.iter().position(|k| k.name == name) {
        return kinds.get_mut(i);
    }
    if kinds.len() == KINDS || kinds.try_reserve(1).is_err() {
        return None;
    }
    kinds.push(Kind { name, ms: 0, cooked: [0; 2] });
    kinds.last_mut()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn round(playing: Playing, reading: bool) -> Round<'static> {
        Round { playing, format: "FLAC 24/96", songs: 331, reading, lit: true, lid: false, fast: false }
    }
    /// So many microseconds in the units of `sys::worked`
    fn work(us: u64) -> u32 {
        ((us * TICKS / 1_000_000) >> sys::WORKED) as u32 + 1
    }
    const PLAY: Key = (0, 0, None, true);
    #[test]
    fn ninety_five_of_a_hundred() {
        let mut a = Answers::NEW;
        (0..95).for_each(|_| a.add(17));
        (0..5).for_each(|_| a.add(400));
        assert_eq!((a.within(50), a.within(95), a.within(96), a.most), (20, 20, 256, 400));
        assert_eq!(Answers::NEW.within(95), 0);
    }
    #[test]
    fn drawing_time_belongs_to_the_last_submission() {
        let mut g = Gauge::new(Date::default(), 48_000);
        let lists = (0, 1, None, false);
        g.picture(PLAY, 0, 0, false, true, 16_000);
        g.nothing(false); // no submission, so the next reading still belongs to PLAY
        g.picture(lists, 12_000, 0, false, true, 48_000);
        g.picture(PLAY, 3_000, 0, false, true, 64_000);
        g.nothing(true);
        g.picture(lists, 99_000, 0, false, true, 96_000);
        assert_eq!([0, 1].map(|i| (g.screens[i].chip.n, g.screens[i].chip.most)), [(1, 12_000), (1, 3_000)]);
    }
    #[test]
    fn a_page_about_a_run() {
        let mut g = Gauge::new(Date::default(), 48_000);
        let (mut now, mut worked) = (400_000, 0);
        g.hands(false, worked, now);
        g.round(&round(Playing::Loading, true), now);
        g.picture(PLAY, 0, work(3_100), true, true, now + 16_000);
        for i in 0..200 {
            // every tenth picture comes one too late
            now += if i % 10 == 9 { 33_430 } else { 16_715 };
            worked += work(3_100);
            g.hands(i % 50 == 1, worked, now);
            g.round(&round(Playing::Yes, i < 100), now);
            g.picture(PLAY, 6_000, worked + work(3_100), i < 100, true, now + 16_000);
        }
        // a pause is no picture that was late, and a button without a picture has no answer
        g.hands(true, worked, now);
        g.nothing(false);
        g.hands(false, worked, now);
        let mut parts = [0; PARTS];
        (parts[2], parts[9], parts[4], parts[0]) = (work(1_250), work(5_900), work(2_400), work(200));
        g.step = Longest { nth: 0, parts, others: [((1_450 * TICKS / 1_000_000) >> UNIT) as u32 + 1, 0] };
        g.picture(PLAY, 6_000, worked + work(9_900), false, true, now + 1_000_000);
        g.battery((4, false), now);
        g.home(43_000);
        for (raw, right) in [([0; 3], 0.0), ([4, -440, -250], 0.0), ([-9, -440, -250], 0.1), ([-300, -400, 0], 0.9)] {
            g.lean(6, raw, right);
        }
        g.lean(6, [300, -400, 0], -0.9);
        assert!(!g.due(19_999_000) && g.due(20_000_000) && !g.due(79_000_000) && g.due(80_000_000));
        // two hours with work in hand, of which it had a quarter for itself
        let halves = |hours: u64| ((hours * 1800 * TICKS) >> UNIT) as u32;
        STEPS.iter().zip([9, halves(4), halves(2), halves(1)]).for_each(|(s, v)| s.store(v, Relaxed));
        let lights =
            lights::Tally { changes: 3, sum: 121, most: 63, fell: [1, 0], said: Some((7, 0)), ..Default::default() };
        let t = g.page(&Facts { least: [5 << 20, 7 << 20], core: 0, lights, ..Facts::default() }, 80_000_000);
        for part in [
            " 3dsx, old console, 80 s\n",
            "cache: gsp refused 2 times
",
            "start, ms: first picture 416, first songs 400, first sound 416, 331 songs; \
             card looked through 1 times in 1855, at most 1855\n",
            "a chosen song is heard after: 16 ms, at most 16 (1 times)\n",
            "buttons and pen: 32 ms, 95 of 100 within 32, at most 32 (2 times)\n",
            "theme 0 play 3D: 202 pictures, main 3.1/9.9 ms, chip 6.0/6.0 ms, late 20; \
             longest, picture 202: files 5.9, upper 2.4, rules 1.2; of it the sound 1.4\n",
            "tilt, toy 6: 4 -440 -250, first to one side -300 -400 0\n",
            "FLAC 24/96: 3 s\n",
            "memory: at least 5120 KB free, 7168 KB for the chips\n",
            "worker on core 0: 9 steps, 7199999 ms; others went before it 3600000, the card 1799999, itself 1800000; ",
            "HOME 1 times, 43 ms at most; battery 0:4\nlights: changed 3 times, seen after 40 ms, at most 63; ",
            "went out by themselves 1, came on 0; the console says 07 (0)\n",
        ] {
            assert!(t.contains(part), "{part}\n{t}");
        }
        assert!(t.len() < 4096);
    }
    #[test]
    fn listening_with_the_lid_closed() {
        let mut g = Gauge::new(Date::default(), 48_000);
        let mut r = round(Playing::Yes, false);
        g.listen(&r, 1000, 3);
        assert!(!g.page(&Facts::default(), 1_000_000).contains("under the lid:"));
        r.lid = true;
        g.listen(&r, 900, 4);
        g.listen(&r, 600, 5);
        r.playing = Playing::Paused;
        g.listen(&r, 4000, 5);
        r.lid = false;
        g.listen(&r, 500, 5);
        r.lid = true;
        g.listen(&r, 500, 20);
        r.playing = Playing::Yes;
        g.listen(&r, 300, 21);
        assert!(g.page(&Facts::default(), 7_800_000).contains("under the lid: playing 1800 ms, gaps 2"));
    }
    #[test]
    fn a_long_run_stays_short() {
        let mut g = Gauge::new(Date::default(), 48_000);
        for i in 0..60u8 {
            for _ in 0..30 {
                g.picture((i, 8, Some(i), true), 99_999, u32::MAX, false, true, 1);
            }
            let format = [b'A' + i % 26, b'0' + i / 26, b' ', b'x'];
            g.round(&Round { format: core::str::from_utf8(&format).unwrap(), ..round(Playing::Yes, false) }, 1 << 40);
            g.battery((i % 6, i % 2 == 0), 1 << 40);
        }
        assert_eq!((g.screens.len(), g.kinds.len(), g.battery.len()), (SCREENS, KINDS, 24));
        assert!(g.page(&Facts::default(), 1 << 40).len() < 6 << 10);
    }
}
