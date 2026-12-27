// SPDX-License-Identifier: GPL-3.0-only
//! The hands that hold the console, and the words for what they do: one line for each thing, so that a script can be written
//! and what a monkey did can be repeated.
//!
//!   press A for 60ms            press L+R for 2s           touch 160 134 for 60ms
//!   drag 160 180 to 160 60 for 300ms                       pad 0.8 0 for 1s, stick 0 -1 for 1s
//!   ground 0 1 0                shake 0.8 for 500ms
//!   drag 160 180 to 160 60 for 300ms held                  not let go at the end: whatever comes next happens meanwhile, until `let go`
//!   tilt 0.2 -0.1               depth 0.5                  volume 40
//!   lid close, lid open         plug in, plug out          home, back
//!   wait 3s                     shot name
//!   sees room, sees code http://a.example, sees dark, sees nothing      what is before the cameras
//!   hears quiet, hears blow, hears hum, hears FILE.wav, hears nothing   and before the microphone
//!   camera both, camera outer, camera inner, camera off, microphone on, microphone off       as if a page had asked for it
//!   timer 3s, timer 3s song, timer off                     the kitchen timer, with the bell or a song
//!   set Theme 2, play songs, play mixed                    as if it had been chosen on the screens
//!   card pull, card insert, card full, card room, card stall 4800ms, card errors 3, card shorts 5, card one in 100
//!   card damage /Music/a.mp3    card remove /Music/a.mp3
//!   cut                         the power goes, and it is switched on again (`cut length`, `cut junk`: see shelf::Torn)
//!   again                       the app is left and started again, `close`: the end, nothing after it is read
//!   expect playing, paused, stopped, sound, silence, asleep, awake, looking, listening, resting (neither), title ..., at 1:12      with `within 2s`: waits for it
use crate::card::{Blow, Faults};
use crate::senses::{Sight, Sound};
use crate::shelf::{Shelf, Torn};
use crate::sim::{Ns, MS, SEC};
use crate::trace::Law;
use crate::world::{Before, Setup, World};
use ft_engine::State;
use ft_shell::Happened;
use ft_view::model::{Clock, Eye, Wake};
use ft_view::{Intent, Keys, Setting};
use std::fmt::{self, Display};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Wait(u32),
    Press(Keys, u32),
    Touch((f32, f32), u32),
    Drag((f32, f32), (f32, f32), u32),
    Pad((f32, f32), u32),
    Stick((f32, f32), u32),
    Tilt((f32, f32)),
    Ground([f32; 3]),
    /// So hard, 0 to 1, up and down four times a second
    Shake(f32, u32),
    /// The same, and it is not let go
    Held(Box<Do>),
    LetGo,
    Depth(f32),
    Volume(u8),
    Sees(Sight),
    Look(Eye),
    Listen(bool),
    /// `true`: a song instead of the bell
    Timer(Option<(u32, bool)>),
    Hears(Sound),
    Lid(bool),
    Plug(bool),
    Home,
    Back,
    Card(Order),
    Cut(Torn),
    Again,
    /// The clock of the console is set to another time: so many seconds away
    Clock(i64),
    Battery(u8, bool),
    /// So many KB of memory are left, in large pieces. `None`: enough
    Memory(Option<u32>),
    /// The `n`th request for memory from now on is refused
    Refuse(u32),
    Shot(String),
    Set(Setting, i32),
    /// All songs; `true`: mixed
    Play(bool),
    /// Lists, files and names are changed: which way, which list, row and song, says the number (`edit`)
    Change(u32),
    Expect(Expect, u32),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Pull,
    Insert,
    Full(bool),
    Stall(u32),
    Errors(u32),
    Shorts(u32),
    OneIn(u32),
    /// The call after so many others
    At(u32, Blow),
    Damage(String),
    Remove(String),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Expect {
    Playing,
    Paused,
    Stopped,
    Sound,
    Silence,
    Asleep,
    Awake,
    Looking,
    Listening,
    /// Neither microphone nor camera is open.
    Resting,
    Title(String),
    /// Within a second of this place
    At(u32),
}
const KEYS: [(&str, Keys); 14] = [
    ("A", Keys::A),
    ("B", Keys::B),
    ("SELECT", Keys::SELECT),
    ("START", Keys::START),
    ("RIGHT", Keys::RIGHT),
    ("LEFT", Keys::LEFT),
    ("UP", Keys::UP),
    ("DOWN", Keys::DOWN),
    ("R", Keys::R),
    ("L", Keys::L),
    ("X", Keys::X),
    ("Y", Keys::Y),
    ("ZL", Keys::ZL),
    ("ZR", Keys::ZR),
];
/// A tap of a finger
const TAP: u32 = 60;

fn ms(w: &str) -> Option<u32> {
    let (n, unit) = w.split_at(w.find(|c: char| c.is_ascii_alphabetic())?);
    let unit = match unit {
        "ms" => 1.0,
        "s" => 1000.0,
        "min" => 60_000.0,
        "h" => 3_600_000.0,
        // pictures of the screen
        "f" => 1000.0 / 59.83,
        _ => return None,
    };
    Some((n.parse::<f64>().ok()? * unit).ceil() as u32)
}
/// `1:12` or `72s`
fn clock(w: &str) -> Option<u32> {
    match w.split_once(':') {
        Some((m, s)) => Some(m.parse::<u32>().ok()? * 60_000 + s.parse::<u32>().ok()? * 1000),
        None => ms(w),
    }
}
/// One line. `None` for empty lines, remarks, and what only the emulator needs to be told (`tools/emu`).
pub fn read(line: &str) -> Result<Option<Do>, String> {
    let line = line.split(" #").next().unwrap_or("").trim();
    let word = line.split(' ').next().unwrap_or("");
    if line.is_empty() || line.starts_with('#') || word == "look" || line.starts_with("expect gaps") {
        return Ok(None);
    }
    parse(line).map(Some).ok_or_else(|| format!("not understood: {line}"))
}
fn parse(line: &str) -> Option<Do> {
    let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
    if head == "expect" {
        let (what, within) = match rest.rsplit_once(" within ") {
            Some((a, t)) => (a, ms(t)?),
            None => (rest, 0),
        };
        let (word, more) = what.split_once(' ').unwrap_or((what, ""));
        let e = match word {
            "playing" => Expect::Playing,
            "paused" => Expect::Paused,
            "stopped" => Expect::Stopped,
            "sound" => Expect::Sound,
            "silence" => Expect::Silence,
            "asleep" => Expect::Asleep,
            "awake" => Expect::Awake,
            "looking" => Expect::Looking,
            "listening" => Expect::Listening,
            "resting" => Expect::Resting,
            "title" => Expect::Title(more.into()),
            "at" => Expect::At(clock(more)?),
            _ => return None,
        };
        return Some(Do::Expect(e, within));
    }
    if head == "shot" {
        return Some(Do::Shot(rest.into()));
    }
    if let Some(what) = line.strip_suffix(" held") {
        let what = parse(what)?;
        let hand =
            matches!(what, Do::Press(..) | Do::Touch(..) | Do::Drag(..) | Do::Pad(..) | Do::Stick(..) | Do::Shake(..));
        return hand.then(|| Do::Held(Box::new(what)));
    }
    let (rest, long) = match rest.rsplit_once(" for ") {
        Some((a, t)) => (a, Some(ms(t)?)),
        None => (rest, None),
    };
    let w: Vec<&str> = rest.split_whitespace().collect();
    let n = |i: usize| w.get(i)?.parse::<f32>().ok();
    let two = |i: usize| Some((n(i)?, n(i + 1)?));
    let rest_of = |i: usize| rest.splitn(i + 1, ' ').nth(i).map(String::from);
    Some(match (head, w.first().copied().unwrap_or("")) {
        ("wait", t) => Do::Wait(ms(t)?),
        ("press", k) => {
            let mut keys = Keys::default();
            for k in k.split('+') {
                keys = keys | KEYS.iter().find(|n| n.0 == k)?.1;
            }
            Do::Press(keys, long.unwrap_or(TAP))
        }
        ("touch", _) => Do::Touch(two(0)?, long.unwrap_or(TAP)),
        ("drag", _) if w.get(2) == Some(&"to") => Do::Drag(two(0)?, two(3)?, long.unwrap_or(300)),
        ("pad", _) => Do::Pad(two(0)?, long?),
        ("stick", _) => Do::Stick(two(0)?, long?),
        ("tilt", _) => Do::Tilt(two(0)?),
        ("ground", _) if w.len() == 3 => {
            let v = [n(0)?, n(1)?, n(2)?];
            (v.iter().all(|x| x.is_finite() && x.abs() <= 1.) && v != [0.; 3]).then_some(Do::Ground(v))?
        }
        ("let", "go") => Do::LetGo,
        ("shake", _) => Do::Shake(n(0)?, long?),
        ("depth", _) => Do::Depth(n(0)?),
        ("volume", v) => Do::Volume(v.parse().ok()?),
        ("sees", what) => Do::Sees(match what {
            "room" => Sight::Room,
            "code" => Sight::Code(rest_of(1)?),
            "dark" => Sight::Dark,
            "nothing" => Sight::Nothing,
            _ => return None,
        }),
        ("camera", "both") => Do::Look(Eye::Both),
        ("camera", "outer") => Do::Look(Eye::Outer),
        ("camera", "inner") => Do::Look(Eye::Inner),
        ("camera", "off") => Do::Look(Eye::Off),
        ("microphone", "on") => Do::Listen(true),
        ("microphone", "off") => Do::Listen(false),
        ("timer", "off") => Do::Timer(None),
        ("timer", t) => Do::Timer(Some((ms(t)?, w.get(1) == Some(&"song")))),
        ("hears", what) => Do::Hears(match what {
            "quiet" => Sound::Quiet,
            "blow" => Sound::Blow,
            "hum" => Sound::Hum,
            "nothing" => Sound::Nothing,
            _ => Sound::file(rest)?,
        }),
        ("lid", "close") => Do::Lid(true),
        ("lid", "open") => Do::Lid(false),
        ("plug", "in") => Do::Plug(true),
        ("plug", "out") => Do::Plug(false),
        ("set", name) => {
            let s = Setting::ALL.into_iter().find(|s| format!("{s:?}") == name)?;
            Do::Set(s, w.get(1)?.parse().ok()?)
        }
        ("play", "songs") => Do::Play(false),
        ("play", "mixed") => Do::Play(true),
        ("change", n) => Do::Change(n.parse().ok()?),
        ("home", "") => Do::Home,
        ("back", "") => Do::Back,
        ("cut", "") => Do::Cut(Torn::Short),
        ("cut", "length") => Do::Cut(Torn::Length),
        ("cut", "junk") => Do::Cut(Torn::Junk),
        ("again", "") => Do::Again,
        ("clock", s) => Do::Clock(s.parse().ok()?),
        ("battery", v) => Do::Battery(v.parse().ok()?, w.get(1) == Some(&"charging")),
        ("memory", "enough") => Do::Memory(None),
        ("memory", kb) => Do::Memory(Some(kb.parse().ok()?)),
        ("refuse", n) => Do::Refuse(n.parse().ok()?),
        ("card", what) => Do::Card(match what {
            "pull" => Order::Pull,
            "insert" => Order::Insert,
            "full" => Order::Full(true),
            "room" => Order::Full(false),
            "stall" => Order::Stall(ms(w.get(1)?)?),
            "errors" => Order::Errors(n(1)? as u32),
            "shorts" => Order::Shorts(n(1)? as u32),
            "one" => Order::OneIn(n(2)? as u32),
            "at" => {
                let blow = match *w.get(2)? {
                    "stall" => Blow::Stall(ms(w.get(3)?)? as Ns * MS),
                    "errors" => Blow::Errors(n(3)? as u32),
                    "gone" => Blow::Gone,
                    _ => return None,
                };
                Order::At(n(1)? as u32, blow)
            }
            "damage" => Order::Damage(rest_of(1)?),
            "remove" => Order::Remove(rest_of(1)?),
            _ => return None,
        }),
        _ => return None,
    })
}
/// What an owner changes, by a number. Lists, rows and songs that there are not are asked for as well.
fn edit(n: u32) -> Intent {
    let (what, list, row, song) = (n % 16, n / 16 % 6, n / 96 % 24, n / 2_304 % 64);
    let name = ["a", "A", "밤: 길", "이름 이름", "...", "x"][(song % 6) as usize];
    match what {
        0 | 1 => Intent::NewList(name.into(), what == 0),
        2..=4 => Intent::ListAdd(list, vec![song, row, song + 1]),
        5 | 6 => Intent::ListRemove(list, row),
        7..=9 => Intent::ListMove(list, row, song % 24),
        10 => Intent::ListName(list, name.into()),
        11 => Intent::ListThrow(list),
        12 => Intent::Throw(song),
        13 => Intent::Rename(song, format!("{name} {row}")),
        14 => Intent::Remove(row),
        _ => Intent::Move(row, song % 24),
    }
}
impl Display for Do {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let two = |p: &(f32, f32)| format!("{} {}", p.0, p.1);
        match self {
            Do::Wait(t) => write!(f, "wait {t}ms"),
            Do::Press(k, t) => {
                let names: Vec<_> = KEYS.iter().filter(|n| k.has(n.1)).map(|n| n.0).collect();
                write!(f, "press {} for {t}ms", names.join("+"))
            }
            Do::Touch(p, t) => write!(f, "touch {} for {t}ms", two(p)),
            Do::Drag(a, b, t) => write!(f, "drag {} to {} for {t}ms", two(a), two(b)),
            Do::Pad(p, t) => write!(f, "pad {} for {t}ms", two(p)),
            Do::Stick(p, t) => write!(f, "stick {} for {t}ms", two(p)),
            Do::Ground([x, y, z]) => write!(f, "ground {x} {y} {z}"),
            Do::Shake(p, t) => write!(f, "shake {p} for {t}ms"),
            Do::Held(what) => write!(f, "{what} held"),
            Do::LetGo => f.write_str("let go"),
            Do::Tilt(p) => write!(f, "tilt {}", two(p)),
            Do::Depth(d) => write!(f, "depth {d}"),
            Do::Volume(v) => write!(f, "volume {v}"),
            Do::Sees(Sight::Code(text)) => write!(f, "sees code {text}"),
            Do::Sees(s) => write!(f, "sees {}", format!("{s:?}").to_lowercase()),
            Do::Look(e) => write!(f, "camera {}", format!("{e:?}").to_lowercase()),
            Do::Timer(None) => write!(f, "timer off"),
            Do::Timer(Some((ms, song))) => write!(f, "timer {ms}ms{}", if *song { " song" } else { "" }),
            Do::Listen(on) => write!(f, "microphone {}", if *on { "on" } else { "off" }),
            Do::Hears(Sound::File(path, _)) => write!(f, "hears {path}"),
            Do::Hears(s) => write!(f, "hears {}", format!("{s:?}").to_lowercase()),
            Do::Lid(c) => write!(f, "lid {}", if *c { "close" } else { "open" }),
            Do::Plug(i) => write!(f, "plug {}", if *i { "in" } else { "out" }),
            Do::Home => f.write_str("home"),
            Do::Back => f.write_str("back"),
            Do::Cut(Torn::Short) => f.write_str("cut"),
            Do::Cut(Torn::Length) => f.write_str("cut length"),
            Do::Cut(Torn::Junk) => f.write_str("cut junk"),
            Do::Again => f.write_str("again"),
            Do::Clock(s) => write!(f, "clock {s}"),
            Do::Battery(v, on) => write!(f, "battery {v}{}", if *on { " charging" } else { "" }),
            Do::Memory(None) => f.write_str("memory enough"),
            Do::Memory(Some(kb)) => write!(f, "memory {kb}"),
            Do::Refuse(n) => write!(f, "refuse {n}"),
            Do::Shot(n) => write!(f, "shot {n}"),
            Do::Set(s, v) => write!(f, "set {s:?} {v}"),
            Do::Play(mixed) => write!(f, "play {}", if *mixed { "mixed" } else { "songs" }),
            Do::Change(n) => write!(f, "change {n}"),
            Do::Card(o) => match o {
                Order::Pull => f.write_str("card pull"),
                Order::Insert => f.write_str("card insert"),
                Order::Full(on) => write!(f, "card {}", if *on { "full" } else { "room" }),
                Order::Stall(t) => write!(f, "card stall {t}ms"),
                Order::Errors(n) => write!(f, "card errors {n}"),
                Order::Shorts(n) => write!(f, "card shorts {n}"),
                Order::OneIn(n) => write!(f, "card one in {n}"),
                Order::At(n, Blow::Stall(t)) => write!(f, "card at {n} stall {}ms", t / MS),
                Order::At(n, Blow::Errors(k)) => write!(f, "card at {n} errors {k}"),
                Order::At(n, Blow::Gone) => write!(f, "card at {n} gone"),
                Order::Damage(p) => write!(f, "card damage {p}"),
                Order::Remove(p) => write!(f, "card remove {p}"),
            },
            Do::Expect(e, t) => {
                match e {
                    Expect::Title(s) => write!(f, "expect title {s}")?,
                    Expect::At(ms) => write!(f, "expect at {ms}ms")?,
                    e => write!(f, "expect {}", format!("{e:?}").to_lowercase())?,
                }
                if *t > 0 {
                    write!(f, " within {t}ms")?;
                }
                Ok(())
            }
        }
    }
}

/// A console in somebody's hands
pub struct Machine {
    pub w: Arc<World>,
    threads: Vec<std::thread::JoinHandle<()>>,
    /// Lid and plug as the player knows them
    told: (bool, bool),
    halted: bool,
    /// What the hand does now stays as it is at the end of the line
    held: bool,
    /// Where pictures go
    pub shots: PathBuf,
}
impl Machine {
    pub fn boot(setup: Setup) -> Machine {
        // the hand may still belong to the console before this one
        crate::sim::stand();
        let w = World::new(setup);
        w.sim.sit();
        watch(&w);
        let threads = w.threads();
        w.sim.begin(crate::sim::Who::Main);
        let mut m = Machine { w, threads, told: (false, false), halted: false, held: false, shots: "shots".into() };
        m.sync();
        m
    }
    fn now(&self) -> Ns {
        self.w.sim.now()
    }
    pub fn dead(&self) -> bool {
        self.w.things().dead
    }
    /// Lets the time go by.
    pub fn run(&mut self, ms: u64) {
        let end = self.now() + ms * MS;
        while !self.dead() {
            let left = end.saturating_sub(self.now());
            self.w.sim.sleep(left);
            if left == 0 {
                break;
            }
            if self.w.things().asleep && !self.halted {
                self.w.sim.halt(true);
                self.halted = true;
            }
        }
    }
    /// Waits for something, at most so long.
    fn until(&mut self, most: u32, yes: impl Fn(&World) -> bool) -> bool {
        let end = self.now() + most as Ns * MS;
        while !yes(&self.w) {
            if self.now() >= end || self.dead() {
                return false;
            }
            self.run(5);
        }
        true
    }
    /// Tells the player of the lid and the plug, unless it is away or asleep: then it finds out afterwards.
    fn sync(&mut self) {
        let (lid, plug, busy) = {
            let t = self.w.things();
            (t.lid, t.plug, t.away || t.asleep)
        };
        if busy {
            return;
        }
        if std::mem::replace(&mut self.told.0, lid) != lid {
            self.w.event(Happened::Lid(lid));
        }
        if std::mem::replace(&mut self.told.1, plug) != plug {
            self.w.event(Happened::Plug(plug));
        }
    }
    fn wake_up(&mut self) {
        let slept = std::mem::take(&mut self.w.things().asleep);
        if std::mem::take(&mut self.halted) {
            self.w.sim.go_on();
        }
        if slept {
            self.w.event(Happened::Awake);
        }
    }
    fn lid(&mut self, closed: bool) {
        let now = self.now();
        let after = {
            let mut t = self.w.things();
            if t.lid == closed {
                return;
            }
            (t.lid, t.lid_at) = (closed, now);
            t.dice(100)
        };
        if !closed {
            self.wake_up();
        }
        self.run(after as u64);
        self.sync();
        if closed && self.w.things().away && !self.halted {
            // an app that is not in front always lets the console sleep
            self.w.sim.halt(true);
            self.halted = true;
        }
    }
    fn plug(&mut self, plugged: bool) {
        if self.w.things().plug == plugged {
            return;
        }
        // the contact comes and goes for a while
        let changes = 1 + 2 * self.w.things().dice(if plugged { 5 } else { 2 });
        for _ in 0..changes {
            let now = self.now();
            let (after, rest) = {
                let mut t = self.w.things();
                (t.plug, t.plug_at) = (!t.plug, now);
                (t.dice(20), t.dice(90))
            };
            self.run(after as u64);
            self.sync();
            self.run(rest as u64);
        }
    }
    fn home(&mut self) {
        let busy = {
            let t = self.w.things();
            t.away || t.asleep || t.lid
        };
        if busy {
            return;
        }
        self.w.event(Happened::Away);
        // while it starts it waits for the card before it can listen to anybody
        let most = if self.w.things().shown.at == 0 { 8000 } else { 2000 };
        if !self.until(most, |w| w.things().away) {
            self.w.broke(Law::Home, format!("no answer after {most} ms"));
        }
        // whether the other threads go on meanwhile is not known: try both
        if self.w.things().dice(2) == 0 {
            self.w.sim.halt(false);
            self.halted = true;
        }
    }
    fn back(&mut self) {
        if !self.w.things().away || self.w.things().lid {
            return;
        }
        if std::mem::take(&mut self.halted) {
            self.w.sim.go_on();
        }
        // as in `app/src/life.rs`: first whether the headphones are as they were
        let plug = self.w.things().plug;
        if std::mem::replace(&mut self.told.1, plug) != plug {
            self.w.event(Happened::Plug(plug));
        }
        self.w.event(Happened::Back);
        self.until(1000, |w| !w.things().away);
        self.sync();
    }
    /// Lets go. No hand does the next thing in the same moment.
    fn let_go(&mut self, f: impl Fn(&mut crate::world::Hands)) {
        if self.held {
            return;
        }
        let ms = 25 + self.w.things().dice(25);
        self.hold(ms, f);
    }
    fn want(&mut self, i: Intent) {
        // the screens are off or show something else: nobody can choose there
        let t = self.w.things();
        let there = !(t.asleep || t.away);
        drop(t);
        if there {
            self.w.want(i);
        }
        self.run(20);
    }
    fn hold(&mut self, ms: u32, f: impl Fn(&mut crate::world::Hands)) {
        self.w.hands(f);
        self.run(ms as u64);
    }
    /// Does it. Gives back a card when the console was switched off by it.
    pub fn act(&mut self, d: &Do) -> Option<Shelf> {
        self.w.say(format!("> {d}"));
        crate::marks::note(|| format!("> {d}"));
        match d {
            Do::Wait(t) => self.run(*t as u64),
            Do::Press(k, t) => {
                self.hold(*t, |h| h.keys = *k);
                self.let_go(|h| h.keys = Keys::default());
            }
            Do::Touch(p, t) => {
                self.hold(*t, |h| h.touch = Some(*p));
                self.let_go(|h| h.touch = None);
            }
            Do::Drag(a, b, t) => {
                let n = (*t / 12).max(1);
                for i in 0..=n {
                    let x = i as f32 / n as f32;
                    self.hold(12, |h| h.touch = Some((a.0 + (b.0 - a.0) * x, a.1 + (b.1 - a.1) * x)));
                }
                self.let_go(|h| h.touch = None);
            }
            Do::Pad(p, t) => {
                self.hold(*t, |h| h.pad = *p);
                self.let_go(|h| h.pad = (0.0, 0.0));
            }
            Do::Stick(p, t) => {
                self.hold(*t, |h| h.stick = *p);
                self.let_go(|h| h.stick = (0.0, 0.0));
            }
            Do::Shake(p, t) => {
                self.hold(*t, |h| h.shake = *p);
                self.let_go(|h| h.shake = 0.0);
            }
            Do::Held(what) => {
                self.held = true;
                let cut = self.act(what);
                self.held = false;
                return cut;
            }
            Do::LetGo => self.let_go(|h| (h.keys, h.touch, h.pad, h.stick, h.shake) = Default::default()),
            Do::Ground(v) => self.hold(0, |h| h.ground = Some(ft_view::Input::direction(*v))),
            Do::Tilt(p) => self.hold(0, |h| h.tilt = *p),
            Do::Depth(v) => self.hold(0, |h| h.depth = *v),
            Do::Volume(v) => self.w.things().volume = *v,
            Do::Sees(s) => self.w.things().senses.sight = s.clone(),
            Do::Hears(s) => self.w.things().senses.sound = s.clone(),
            Do::Look(eye) => self.w.want(Intent::Eye(*eye)),
            Do::Listen(on) => self.w.want(Intent::Sensors(if *on { 4 } else { 0 })),
            Do::Lid(c) => self.lid(*c),
            Do::Plug(i) => self.plug(*i),
            Do::Home => self.home(),
            Do::Back => self.back(),
            Do::Card(o) => self.card(o),
            Do::Cut(how) => return Some(self.w.card.cut(*how)),
            Do::Again => return Some(self.end()),
            Do::Clock(s) => self.w.things().clock += s,
            Do::Battery(v, on) => self.w.things().battery = Some((*v, *on)),
            // a console that has begun anew has all its memory, and nobody else takes any of it while the player starts
            Do::Memory(Some(_)) if self.w.things().shown.at == 0 => {}
            Do::Memory(kb) => {
                self.w.count.squeeze(kb.map(|kb| (kb as usize) << 10));
                let now = self.now();
                let mut t = self.w.things();
                // music that finds no room is not heard
                t.rough = t.rough.max(now + if kb.is_some() { 3600 } else { 30 } * SEC);
            }
            Do::Refuse(n) => self.w.count.refuse(*n as u64),
            Do::Shot(name) => {
                let path = self.shots.join(format!("{name}.png"));
                self.w.things().shot = Some(path);
                self.w.sim.wake(crate::sim::Who::Main);
                self.until(1000, |w| w.things().shot.is_none());
            }
            Do::Set(s, v) => self.want(Intent::Set(*s, *v)),
            Do::Timer(t) => {
                if let Some((ms, _)) = t {
                    // the ear cannot tell places in the song through a bell
                    let end = self.now() + (*ms as Ns + 63_000) * MS;
                    let mut t = self.w.things();
                    t.rough = t.rough.max(end);
                }
                self.want(Intent::Wake(Clock::Timer, t.map(|(at, song)| Wake { at, song, days: 0 })))
            }
            Do::Change(n) => {
                self.w.things().edits = true;
                self.want(edit(*n))
            }
            Do::Play(mixed) => self.want(Intent::PlayAll(ft_view::Shelf::Songs, *mixed)),
            Do::Expect(e, within) => {
                if !self.until(*within, |w| holds(w, e)) && !self.dead() {
                    let t = self.w.things();
                    let (n, title) = (t.shown.now, t.shown.title.clone());
                    drop(t);
                    self.w.broke(Law::Expect, format!("{d}; it is {:?} at {} ms, {title}", n.state, n.ms));
                }
            }
        }
        None
    }
    fn card(&mut self, o: &Order) {
        let c = &self.w.card;
        match o {
            Order::Pull => c.faults(|f| f.gone = true),
            Order::Insert => c.faults(|f| *f = Faults::default()),
            Order::Full(on) => c.faults(|f| f.full = *on),
            Order::Stall(t) => c.faults(|f| f.stall = *t as Ns * MS),
            Order::Errors(n) => c.faults(|f| f.errors = *n),
            Order::Shorts(n) => c.faults(|f| f.shorts = *n),
            Order::OneIn(n) => c.faults(|f| f.one_in = *n),
            Order::At(n, blow) => c.faults(|f| f.at = Some((*n, *blow))),
            Order::Damage(p) => _ = c.edit(|s| s.damage(p, 1, 200)),
            Order::Remove(p) => _ = c.edit(|s| s.apply(&crate::shelf::Op::Remove(p.clone()))),
        }
        let now = self.now();
        let mut t = self.w.things();
        t.rough = match o {
            // hard on the heels of a jump there is nothing in hand yet
            Order::Stall(ms) if now < t.touched.max(t.held).max(t.event) + 2 * SEC => {
                t.rough.max(now + *ms as Ns * MS + 2 * SEC)
            }
            // these alone must not be heard
            Order::Stall(_) | Order::Shorts(_) | Order::Full(_) | Order::At(_, Blow::Stall(_)) => t.rough,
            // the noise of a broken song comes whenever it is its turn
            Order::Damage(_) => Ns::MAX,
            Order::Insert if t.rough < Ns::MAX => now + 30 * SEC,
            Order::Remove(_) => t.rough.max(now + 60 * SEC),
            _ => t.rough.max(now + 3600 * SEC),
        };
    }
    /// Leaves the app the proper way. Returns the card.
    pub fn end(&mut self) -> Shelf {
        if self.halted {
            self.wake_up();
            self.w.sim.go_on();
            self.halted = false;
        }
        self.w.event(Happened::Closing);
        if !self.until(60_000, |w| w.things().ended) && !self.dead() {
            self.w.broke(Law::Home, "does not end".into());
        }
        self.w.card.cut(Torn::Short)
    }
    /// What the next start has to know. `None`: faults of the card or of the memory may have cost something
    pub fn before(&self, proper: bool) -> Option<Before> {
        let t = self.w.things();
        let sound = t.rough == 0 && self.w.card.sound() && self.w.count.read().refused == 0;
        let any: Vec<_> = t.kept.iter().map(|k| k.1.clone()).collect();
        (sound && !any.is_empty()).then_some(Before { any, proper, edits: t.edits })
    }
}
/// A thread of the player that never comes back would stop everything without a word. The hand may take its time, and a
/// console that is switched off needs no watchman.
fn watch(w: &Arc<World>) {
    // Checking the clock must not keep the whole machine alive after shutdown.
    let sim = Arc::downgrade(&w.sim);
    let w = Arc::downgrade(w);
    std::thread::spawn(move || {
        let (mut last, mut same) = (0, 0);
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let Some(sim) = sim.upgrade().filter(|s| !s.over()) else { return };
            let beats = sim.beats.load(std::sync::atomic::Ordering::Relaxed);
            let turn = sim.turn();
            same = if beats == last && turn != Some(crate::sim::Who::Hand) { same + 1 } else { 0 };
            last = beats;
            if same == 60 {
                let Some(w) = w.upgrade().filter(|w| !w.sim.over()) else { return };
                // not eprintln: a test would swallow it
                let mut e = std::io::stderr();
                _ = writeln!(e, "nothing has moved for a minute; the turn is with {turn:?}");
                if let Some(t) = w.try_things() {
                    t.trace.lines.iter().for_each(|l| _ = writeln!(e, "{l}"));
                }
                std::process::exit(3);
            }
        }
    });
}
impl Drop for Machine {
    fn drop(&mut self) {
        self.w.sim.end();
        for t in self.threads.drain(..) {
            _ = t.join();
        }
        self.w.empty();
    }
}
fn holds(w: &World, e: &Expect) -> bool {
    let t = w.things();
    let s = &t.shown;
    let ms = s.now.ms as u64 + if s.now.state == State::Playing { (w.sim.now() - s.at) / MS } else { 0 };
    match e {
        Expect::Playing => s.now.state == State::Playing,
        Expect::Paused => s.now.state == State::Paused,
        Expect::Stopped => s.now.state != State::Playing,
        Expect::Sound => t.quiet_since().is_none(),
        Expect::Silence => t.quiet_since().is_some_and(|q| q + 20 * MS < w.sim.now()),
        Expect::Asleep => t.asleep,
        Expect::Awake => !t.asleep,
        Expect::Looking => t.senses.eye != Eye::Off,
        Expect::Listening => t.senses.ear,
        Expect::Resting => t.senses.eye == Eye::Off && !t.senses.ear,
        Expect::Title(x) => s.title == *x,
        Expect::At(at) => ms.abs_diff(*at as u64) < SEC / MS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// One script for the desk and for the emulator
    #[test]
    fn the_emulators_scripts_are_understood() {
        for text in [include_str!("../../emu/smoke.txt"), include_str!("../../emu/tour.txt")] {
            for l in text.lines().filter(|l| l.trim() != "close") {
                read(l).unwrap();
            }
        }
    }
    #[test]
    fn what_is_written_can_be_read() {
        for l in [
            "wait 3000ms",
            "press A+ZL for 60ms",
            "touch 160 134.5 for 60ms",
            "drag 160 180 to 160 60 for 300ms",
            "pad 0.8 0 for 1000ms",
            "stick 0 -1 for 50ms",
            "tilt 0.25 -0.5",
            "ground 0 1 0",
            "shake 0.8 for 500ms",
            "drag 160 180 to 160 60 for 300ms held",
            "let go",
            "depth 1",
            "volume 0",
            "lid close",
            "plug out",
            "home",
            "back",
            "cut",
            "cut junk",
            "again",
            "card stall 4800ms",
            "card one in 100",
            "card at 17 stall 4800ms",
            "card at 0 errors 3",
            "card at 5 gone",
            "clock -86400",
            "battery 1 charging",
            "memory 200",
            "memory enough",
            "refuse 1234",
            "card damage /Music/a b/노래 1.wav",
            "shot the first page",
            "expect title 여름 끝의 버스 within 2000ms",
            "expect at 72000ms",
            "expect silence",
            "expect looking within 100ms",
            "sees code http://192.168.0.7/노래 1",
            "sees nothing",
            "hears blow",
            "camera both",
            "microphone off",
            "timer 3000ms song",
            "timer off",
        ] {
            let d = read(l).unwrap().unwrap();
            assert_eq!(d.to_string(), l);
        }
        assert_eq!(read("expect at 1:12"), Ok(Some(Do::Expect(Expect::At(72_000), 0))));
        assert_eq!(read("wait 1.5s # a while"), Ok(Some(Do::Wait(1500))));
        assert_eq!((read("  # nothing"), read("")), (Ok(None), Ok(None)));
        for l in ["press Q", "touch 3", "wait", "wait 5", "lid", "expect", "card", "home now"] {
            assert!(read(l).is_err(), "{l}");
        }
    }
}
