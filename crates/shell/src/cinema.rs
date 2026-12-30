// SPDX-License-Identifier: MIT
//! The film that is open (`Intent::Film`): its sound goes the way of a song through the engine and is the clock, its pictures
//! come from a thread of their own (`ft_video::reel`). The song waits meanwhile and is loaded again at its place afterwards.
use crate::song::FILM;
use crate::ui::Ui;
use crate::Happened;
use alloc::{boxed::Box, format, string::String, sync::Arc, vec::Vec};
use core::sync::atomic::Ordering::Relaxed;
use ft_draw::Upload;
use ft_engine::{Event, State as Engine, Track};
use ft_play::Ask;
use ft_video::reel::{About, Link, State};
use ft_video::Stereo;
use ft_view::model::{Film, Pair, Reeling, Screen};
use ft_view::Intent;

/// What the engine calls the sound of a film
pub const TAG: u32 = u32::MAX;
/// Milliseconds allowed for opening and for a first picture. Only after we have seen one may sound go on alone.
const PATIENCE: u64 = 8_000;
/// How far the keys for the song before and after go in a film
const STEP: i32 = 10_000;
/// The last seconds before the sleep timer ends become silent, as with a song.
const FADE: u32 = 20_000;

/// The thread with the decoder, and the memory for its pictures
pub trait Projector {
    /// Ready for another one? The thread of the film before may still be at work.
    fn free(&mut self) -> bool;
    /// `None`: no memory for it.
    fn open(&mut self, path: &str, force: bool) -> Option<Arc<Link>>;
    /// Ends by itself in the background; `wait`: everything has been given back when it returns.
    fn close(&mut self, wait: bool);
    /// Size of `Tex::FILM`, once the film is open
    fn tex(&self) -> (u16, u16);
    /// The pictures, where they do not go to the chip by themselves
    fn uploads(&mut self, _out: &mut Vec<Upload>) {}
}

#[derive(Default)]
pub(crate) struct Cinema {
    projector: Option<Box<dyn Projector>>,
    path: String,
    force: bool,
    open: bool,
    /// The console is somewhere else, the thread has ended.
    away: bool,
    link: Option<Arc<Link>>,
    about: Option<Arc<About>>,
    screen: Screen,
    /// The slider for the depth is up.
    pub(crate) deep: bool,
    /// Somebody wants to see it without: the pictures of the right eye are not worked out.
    flat: bool,
    words: u8,
    /// The place to go to that the thread has not been told yet
    go: Option<(u32, bool)>,
    /// Since when it is on the way there
    waits: Option<u64>,
    looks: bool,
    /// It shall run.
    run: bool,
    /// Its sound is in the engine; it can be heard; it has come to its end.
    engine: bool,
    heard: bool,
    ended: bool,
    /// Without a sound: a place, and when that was
    clock: (u32, u64),
    /// A song played before.
    music: bool,
    /// It waits for the bell, and goes on by itself after it.
    held: bool,
    /// When the sleep timer ends the film, and whether its last seconds have begun
    sleep: Option<u64>,
    quiet: bool,
}
impl Cinema {
    pub fn screen(&self) -> Option<&Screen> {
        self.open.then_some(&self.screen)
    }
    pub fn runs(&self) -> bool {
        self.open && self.run
    }
    pub fn has_engine(&self) -> bool {
        self.engine
    }
    /// A song has taken its place.
    pub fn lost_engine(&mut self) {
        if core::mem::take(&mut self.engine) {
            (self.heard, self.run, self.held) = (false, false, false);
            if self.screen.state == Reeling::Runs {
                self.screen.state = Reeling::Still;
            }
        }
    }
    pub fn line(&self, ms: u32, out: &mut String) -> Option<bool> {
        self.link.as_ref()?.line(ms, out)
    }
    fn shut(&mut self, wait: bool) {
        if let Some(link) = self.link.take() {
            link.shut.store(true, Relaxed);
        }
        if let Some(p) = &mut self.projector {
            p.close(wait);
        }
        (self.screen.seen, self.waits, self.go, self.about) = (false, None, None, None);
    }
    fn learn(&mut self, a: &Arc<About>) {
        let s = &mut self.screen;
        s.size = (a.width, a.height);
        s.shape = (a.sar.0.max(1), a.sar.1.max(1));
        s.fps = if a.fps.1 == 0 { 0 } else { (a.fps.0 as u64 * 100 / a.fps.1 as u64).min(100_000) as u32 };
        s.best = (a.limit.width, a.limit.height, a.limit.what);
        s.too_large = a.limit.too_large;
        s.len_ms = a.ms;
        (s.sounds, s.words, s.mute) = (a.sounds.clone(), a.words.clone(), a.mute);
        s.other = a.other.then_some(false);
        s.pair = match a.stereo {
            _ if a.other => Pair::Side,
            Stereo::Flat => Pair::None,
            Stereo::Side(false) => Pair::Side,
            Stereo::Side(true) => Pair::SideCrossed,
            Stereo::Stack(false) => Pair::Stack,
            Stereo::Stack(true) => Pair::StackCrossed,
        };
        self.about = Some(a.clone());
    }
}

impl Ui {
    /// Once for every frame. Returns how long the main thread may rest.
    pub(crate) fn film(&mut self, now: u64) -> u32 {
        if !self.shown.cinema.open || self.shown.cinema.away {
            return u32::MAX;
        }
        self.film_sleeps(now);
        let was = self.shown.cinema.screen.clone();
        let (mut rest, new) = self.film_step(now);
        let c = &mut self.shown.cinema;
        if let Some(p) = &mut c.projector {
            p.uploads(&mut self.uploads);
        }
        if let (Some(both), Some(link)) = (&mut c.screen.other, &c.link) {
            *both = link.both.load(Relaxed);
            let deep = c.deep && !c.flat;
            if link.deep.swap(deep, Relaxed) != deep && deep && !c.run && c.go.is_none() && c.screen.seen {
                // the picture that stands there gets its other half
                (c.go, rest) = (Some((c.screen.ms, false)), 0);
            }
        }
        let s = &c.screen;
        let same = Screen { ms: was.ms, ..s.clone() } == was && s.ms / 500 == was.ms / 500;
        if new || !same {
            self.shown.repaint();
        }
        rest
    }
    /// A stalled opening has no clock to wake it again. Return to the shelf with a reason, leaving music alone.
    fn film_wait(&mut self, now: u64) -> (u32, bool) {
        let c = &mut self.shown.cinema;
        if now.saturating_sub(*c.waits.get_or_insert(now)) < PATIENCE {
            return (20, false);
        }
        c.shut(false);
        c.run = false;
        c.screen.state = Reeling::Failed(ft_base::Error::TooHeavy);
        self.film_return(now);
        (u32::MAX, false)
    }
    fn film_step(&mut self, now: u64) -> (u32, bool) {
        // The song keeps playing while the film is inspected. Both opening it and asking for a still read the card.
        let wait = self.shown.player.playing() && !self.shared.card(now as u32).0;
        let c = &mut self.shown.cinema;
        if c.link.is_none() {
            if !matches!(c.screen.state, Reeling::Opening | Reeling::Still | Reeling::Runs) {
                return (u32::MAX, false);
            }
            if c.projector.is_none() {
                c.projector = self.os.projector();
            }
            let Some(p) = &mut c.projector else {
                c.screen.state = Reeling::Failed(ft_base::Error::Unsupported("picture"));
                return (0, false);
            };
            if wait {
                return (20, false);
            }
            if !p.free() {
                return self.film_wait(now);
            }
            c.link = p.open(&c.path, c.force);
            if c.link.is_none() {
                c.screen.state = Reeling::Failed(ft_base::Error::NoMemory);
                return (0, false);
            }
        }
        let Some(link) = c.link.clone() else { return (u32::MAX, false) };
        let Some((state, about)) = link.told() else { return (1, false) };
        if let Some(line) = link.trouble.get().and_then(|mut t| t.take()) {
            self.os.log(&line);
        }
        let c = &mut self.shown.cinema;
        if let (None, Some(a)) = (&c.about, &about) {
            c.learn(a);
            c.screen.tex = c.projector.as_ref().map_or((0, 0), |p| p.tex());
            // Only a saved place beyond the actual film needs a rewind.
            if c.screen.ms >= c.screen.len_ms && c.screen.len_ms > 0 {
                c.screen.ms = 0;
            }
            c.go = Some((c.screen.ms, false));
        }
        let c = &mut self.shown.cinema;
        match state {
            State::Opening => return self.film_wait(now),
            State::Heavy | State::Failed(_) => {
                let to = if let State::Failed(e) = state { Reeling::Failed(e) } else { Reeling::Heavy };
                if core::mem::replace(&mut c.screen.state, to) != to {
                    if let State::Failed(e) = state {
                        self.os.log(&format!("film: {e:?}"));
                    }
                    self.film_run(false);
                    let c = &mut self.shown.cinema;
                    if let Some(a) = about {
                        // without the video chip less is possible than when it was opened
                        c.screen.best = (a.limit.width, a.limit.height, a.limit.what);
                        c.screen.too_large = a.limit.too_large;
                    }
                    c.shut(false);
                    c.screen.state = to;
                }
                return (u32::MAX, false);
            }
            _ => {}
        }
        if c.screen.state == Reeling::Opening {
            c.screen.state = if c.run { Reeling::Runs } else { Reeling::Still };
        }
        // on the way to another place; while somebody looks for one, one picture after the other
        if let Some((to, near)) = c.go.filter(|g| !g.1 || c.waits.is_none()) {
            if wait {
                return (20, false);
            }
            if !link.go(to, near, c.words as usize) {
                return (1, false);
            }
            (c.go, c.waits, c.looks) = (None, Some(now), near);
            // The state we read above (including Over) belongs to the previous request.
            return (1, false);
        }
        if let Some(since) = c.waits {
            let there = link.ready() || state == State::Over;
            if !there && !c.screen.seen {
                return self.film_wait(now);
            }
            if !there && now.saturating_sub(since) < PATIENCE {
                return (10, false);
            }
            c.waits = None;
            c.screen.seen |= there;
            if c.looks || !c.run {
                return (if c.go.is_some() { 0 } else { u32::MAX }, true);
            }
            self.film_start(now);
        }
        let c = &mut self.shown.cinema;
        if !c.run || c.looks {
            // the picture of a new place may not have been taken yet
            return (if link.due() { 0 } else { u32::MAX }, link.due());
        }
        let n = self.control.now();
        let ms = if c.heard && !c.ended && n.id == TAG {
            c.clock = (n.ms, now);
            n.ms
        } else {
            c.clock.0.saturating_add(now.saturating_sub(c.clock.1) as u32)
        };
        c.screen.ms = if c.screen.len_ms > 0 { ms.min(c.screen.len_ms) } else { ms };
        link.still.store(false, Relaxed);
        let next = link.at(ms);
        let sounds = c.heard && !c.ended && n.state != Engine::Empty;
        // The header can be shorter than the soundtrack. Only the output knows when the last sample was heard.
        if state == State::Over && next.is_none() && !sounds {
            c.screen.state = Reeling::Over;
            self.film_run(false);
            self.film_return(now);
            return (u32::MAX, true);
        }
        // no picture is ready: the thread is behind, or the film has none here
        (next.map_or(10, |n| n.clamp(1, 100)), next == Some(0))
    }
    /// Only a film that is actually starting may borrow the song's output.
    fn film_start(&mut self, now: u64) {
        if !self.shown.cinema.engine {
            self.film_sound();
        }
        let c = &mut self.shown.cinema;
        c.clock = (c.screen.ms, now);
        if c.engine && !c.ended {
            c.heard = true;
            // The worker may still have permission from the pause or the previous song.
            self.shared.set_safe(0, Some(0));
            self.control.resume();
        }
    }
    /// Gives the sound of the film to the engine, at the present place.
    fn film_sound(&mut self) {
        let now = self.now();
        if self.shown.player.playing() {
            self.shown.cinema.music = true;
            self.ask(now, Ask::Pause);
        }
        let c = &mut self.shown.cinema;
        (c.heard, c.ended, c.clock) = (false, false, (c.screen.ms, now));
        c.engine = !c.screen.sounds.is_empty();
        if c.engine {
            let path = format!("{}{FILM}{}", c.path, c.screen.sound.min(c.screen.sounds.len() as u8 - 1));
            let track =
                Track { id: TAG, path: path.as_str().into(), part: Default::default(), gain: 1.0, measure: false };
            self.shared.set_safe(0, Some(0));
            self.control.play(track, c.screen.ms, false);
            // the song has to be loaded once more
            self.dead = true;
        }
    }
    pub(crate) fn film_run(&mut self, run: bool) {
        let now = self.now();
        let c = &mut self.shown.cinema;
        if !c.open || c.away || run && !matches!(c.screen.state, Reeling::Still | Reeling::Opening | Reeling::Over) {
            return;
        }
        c.run = run;
        if !run {
            if c.screen.state == Reeling::Runs {
                c.screen.state = Reeling::Still;
            }
            if c.engine {
                self.control.pause();
            }
            return;
        }
        if c.screen.state == Reeling::Opening {
            return;
        }
        if c.screen.state == Reeling::Over {
            self.film_to(0, false);
        }
        self.shown.cinema.screen.state = Reeling::Runs;
        let c = &mut self.shown.cinema;
        c.looks = false;
        let ready = c.about.is_some() && c.waits.is_none() && c.go.is_none();
        if core::mem::take(&mut c.quiet) {
            self.control.fade(1.0, 300);
        }
        if ready {
            self.film_start(now);
        }
    }
    /// The sleep timer ends a film as it ends a song: it becomes silent, and then it stands still.
    fn film_sleeps(&mut self, now: u64) {
        let left = self.shown.player.sleep_left(now).filter(|_| !self.shown.player.after_song());
        let c = &mut self.shown.cinema;
        let was = core::mem::replace(&mut c.sleep, left.map(|ms| now + ms as u64));
        if was.is_some_and(|at| at <= now) && left.is_none_or(|ms| ms == 0) {
            // A pause, HOME or the bell can outlast the timer.
            (c.music, c.held) = (false, false);
            self.film_run(false);
        } else if let Some(ms) = left.filter(|&ms| ms <= FADE && c.run && !c.quiet) {
            c.quiet = true;
            self.control.fade(0.0, ms);
        } else if c.quiet && c.run && left.is_none_or(|ms| ms > FADE) {
            c.quiet = false;
            self.control.fade(1.0, 300);
        }
    }
    /// The bell is heard instead of it.
    pub(crate) fn film_waits(&mut self, on: bool) {
        let c = &mut self.shown.cinema;
        let (runs, held) = (c.runs(), c.held);
        c.held = on && runs;
        if on && runs {
            self.film_run(false);
        } else if held && !on {
            self.film_run(true);
        }
    }
    fn film_to(&mut self, ms: u32, near: bool) {
        let c = &mut self.shown.cinema;
        if c.about.is_none() || matches!(c.screen.state, Reeling::Heavy | Reeling::Failed(_)) {
            c.screen.ms = ms;
            return;
        }
        let ms = if c.screen.len_ms > 0 { ms.min(c.screen.len_ms.saturating_sub(1)) } else { ms };
        c.screen.ms = ms;
        c.go = Some((ms, near));
        if c.screen.state == Reeling::Over {
            c.screen.state = if c.run { Reeling::Runs } else { Reeling::Still };
        }
        if !near {
            c.waits = None;
        }
        if c.engine {
            c.heard = false;
            self.control.pause();
            if near {
                return;
            }
            if c.ended {
                // the engine has put it away
                self.film_sound();
            } else {
                self.shared.set_safe(0, Some(0));
                self.control.seek(ms);
            }
        }
    }
    /// Give the output back once, on the last picture or when the tape comes out.
    fn film_return(&mut self, now: u64) {
        let c = &mut self.shown.cinema;
        c.heard = false;
        if core::mem::take(&mut c.engine) {
            self.control.stop();
        }
        if core::mem::take(&mut c.quiet) {
            self.control.fade(1.0, 0);
        }
        if core::mem::take(&mut c.music) && !self.lid && !self.shown.player.playing() {
            self.ask(now, Ask::Toggle);
        }
    }
    pub(crate) fn film_wants(&mut self, now: u64, what: Film) {
        if !self.shown.cinema.open && !matches!(what, Film::Open { .. }) {
            return;
        }
        match what {
            Film::Open { path, from_ms, sound, words, force } => {
                let c = &mut self.shown.cinema;
                c.shut(false);
                (c.path, c.force, c.words, c.open, c.run, c.away) = (path, force, words, true, false, self.lid);
                (c.looks, c.held, c.flat) = (false, false, false);
                c.screen = Screen { ms: from_ms, sound, ..Screen::default() };
                if core::mem::take(&mut c.engine) {
                    self.control.stop();
                }
                (c.heard, c.ended) = (false, false);
            }
            Film::Run(run) => self.film_run(run),
            Film::Seek(ms) => self.film_to(ms, false),
            Film::Look(ms) => self.film_to(ms, true),
            Film::Sound(n) => {
                let run = self.shown.cinema.run;
                self.shown.cinema.screen.sound = n;
                if self.shown.cinema.engine {
                    self.film_sound();
                    let c = &mut self.shown.cinema;
                    if run && c.waits.is_none() && c.go.is_none() {
                        c.heard = true;
                        self.control.resume();
                    }
                }
            }
            Film::Words(n) => {
                self.shown.cinema.words = n;
                let ms = self.shown.cinema.screen.ms;
                self.film_to(ms, false);
            }
            Film::Flat(flat) => self.shown.cinema.flat = flat,
            Film::Close => {
                let c = &mut self.shown.cinema;
                c.shut(false);
                (c.open, c.run, c.heard, c.held) = (false, false, false, false);
                self.film_return(now);
            }
        }
        self.shown.repaint();
    }
    /// Keys that belong to the song belong to the film while one is open.
    pub(crate) fn film_first(&mut self, i: Intent) -> Option<Intent> {
        if !self.shown.cinema.open {
            return Some(i);
        }
        let ms = self.shown.cinema.screen.ms;
        match i {
            Intent::Toggle => {
                let run = !self.shown.cinema.run;
                self.film_run(run);
            }
            Intent::Next => self.film_to(ms.saturating_add_signed(STEP), false),
            Intent::Prev => self.film_to(ms.saturating_add_signed(-STEP), false),
            Intent::Seek(ms) => self.film_to(ms, false),
            Intent::SeekBy(by) => self.film_to(ms.saturating_add_signed(by), false),
            _ => return Some(i),
        }
        self.shown.repaint();
        None
    }
    /// News of its sound
    pub(crate) fn film_said(&mut self, e: &Event) {
        let c = &mut self.shown.cinema;
        if !c.engine {
            return;
        }
        match e {
            Event::Length { ms, .. } if c.screen.len_ms == 0 => c.screen.len_ms = *ms,
            // the pictures go on without it
            Event::Finished { .. } => c.ended = true,
            Event::Failed { why, .. } => {
                (c.ended, c.screen.mute) = (true, true);
                self.os.log(&format!("film sound: {why:?}"));
            }
            _ => {}
        }
    }
    pub(crate) fn film_happened(&mut self, h: Happened) {
        if !self.shown.cinema.open {
            return;
        }
        match h {
            Happened::Plug(false) if self.shown.player.pause_on_unplug() => {
                self.film_run(false);
                let c = &mut self.shown.cinema;
                // Neither the end of an alarm nor ejecting the tape may start sound on the speakers.
                (c.held, c.music) = (false, false);
                if c.engine {
                    self.control.cut();
                }
            }
            Happened::Lid(true) => {
                // Opening the lid silences the bell. It must not also start the film.
                self.shown.cinema.held = false;
                self.film_run(false);
            }
            Happened::Away | Happened::Asleep | Happened::Closing => {
                self.film_run(false);
                let c = &mut self.shown.cinema;
                c.shut(true);
                c.away = true;
            }
            Happened::Back | Happened::Awake => self.shown.cinema.away = false,
            Happened::Lid(false) => self.shown.cinema.away = false,
            _ => {}
        }
        if h == Happened::Closing {
            self.shown.cinema.projector = None;
        }
    }
}
