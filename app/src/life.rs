// SPDX-License-Identifier: GPL-3.0-only
//! From the start to the end: the main thread. It looks at the hands and at the console, lets the player think, draws what has
//! changed, and sleeps whenever there is nothing to do.
use crate::crash::{self, at, At, Stops};
use crate::crew::{self, Crew, Parts};
use crate::eye;
use crate::gauge::{Facts, Gauge, Round};
use crate::gfx::{Done, Gfx, Lost};
use crate::hand::{self, Hand};
use crate::lights;
use crate::look::{self, count, LOOK};
use crate::os::{self, Here};
use crate::sys::{self, System, Told, Who};
use crate::{heap, out, sys::c};
use alloc::{boxed::Box, ffi::CString, format, sync::Arc};
use core::sync::atomic::Ordering::Relaxed;
use ft_base::spent::{self, Part};
use ft_dsp::Rate;
use ft_shell::{Happened, Os, Ui, Wishes};
use ft_view::{Fresh, Input};

pub fn live(mut system: System) {
    let about = system.about;
    // SAFETY: called once, before the first file of the program is opened
    let rom = unsafe { c::rom_open() };
    let here = Arc::new(Here::new(about));
    if !ft_dsp::kernel::short_vectors() {
        here.log("sound: short vectors calculate wrongly here, the resampler goes the plain way");
    }
    let stops = Stops::read();
    if stops.plain > 0 {
        here.log(&format!(
            "pictures: plain, {}, after the picture chip has stopped {} times",
            stops.plain, stops.times
        ));
    }
    let Some(gfx) = Gfx::open(stops.plain) else {
        crash::no_start("no memory for the screens");
        return system.close(); // no thread has begun yet
    };
    let wide = ft_shell::wide(here.card());
    let rate = if wide { Rate::CSND } else { Rate::NDSP };
    let player = match ft_shell::start(here.clone(), Box::new(ft_codec::Libs), rate) {
        Ok(p) if rom => p,
        Ok(_) => return give_up(system, gfx, "the files inside the app cannot be read"),
        Err(_) => return give_up(system, gfx, "no memory for the player"),
    };
    let ft_shell::Player { ui, worker, feeder, cook, voice } = player;
    let Some(crew) = Crew::hire(Parts { feeder, cook, voice, worker }, about.is_new, about.mono, rate, wide) else {
        return give_up(system, gfx, "no threads");
    };
    out::open();
    let mut life = Life {
        ui,
        gfx,
        stops,
        stopped: false,
        here,
        gauge: Gauge::new(os::date(), rate.f64() as u32),
        core: -1,
        hand: Hand::default(),
        input: Input::default(),
        lid: false,
        plug: Plug::default(),
        remote: crate::remote::Remote::default(),
        lit: true,
        wishes: Wishes { lights: true, lower: true, ..Default::default() },
        owed: Fresh::default(),
        again: false,
        news: true,
        drawn_at: 0,
        rest_until: 0,
        lid_look: Now::default(),
        sensor_retry: None,
        volume_look: Now::default(),
        slider: Slider::default(),
        battery_look: Now::default(),
        trouble_look: Now::default(),
        sound_look: Now::default(),
        picture_log: Now::default(),
        could_sleep: 0,
        told: [0; 2],
        missed: 0,
        short: 4 << 20,
        stacks: [0; 7],
    };
    spent::begin(sys::works);
    while life.turn(&mut system) {}
    life.remote.close();
    life.sound();
    // Restore the displays before the final report and before waiting for card writes.
    if system.home_ready() == lights::Outcome::Failed {
        life.here.log("lights: no confirmation before exit");
    }
    life.lights(&mut system);
    life.ui.happened(Happened::Closing);
    // Closing can be the first time the camera worker fails to stop.
    life.measured(&system);
    life.stacks();
    if sys::lost_thread() {
        life.here.log("a page thread did not end in time, leaving the heaps mapped");
    }

    let all = crew.dismiss();
    if !all || sys::lost_thread() {
        // the same memory may still be in use, so nothing is given back
        system.abandon()
    }
    drop(life);
    system.close()
}
fn give_up(mut system: System, gfx: Gfx, why: &str) {
    crash::no_start(why);
    // there is no worker, and nothing else to do
    let w = ft_shell::words(&crate::card::Rom, system.about.tongue());
    // tr: the only thing that is seen when the program cannot start; the console shows it on a page of its own
    let why = w.tr(
        "Fliptune을 시작할 수 없어요. 앱 파일을 SD 카드에 다시 넣어 주세요.",
        "Fliptune cannot start. Please copy the app to the SD card again.",
    );
    system.say(&CString::new(why).unwrap_or_default());
    drop(gfx);
    // some of the threads may be at work already
    system.home_ready();
    system.abandon()
}

/// The headphones. While they are pushed in they come and go for a while; the rules know that and get every change.
#[derive(Default)]
struct Plug {
    contact: bool,
    since: u64,
}
impl Plug {
    /// True if something has changed.
    fn look(&mut self, contact: bool, now: u64) -> bool {
        if contact != self.contact {
            (self.contact, self.since) = (contact, now);
            return true;
        }
        false
    }
    /// Only after a second without a break is it worth cutting off the sound when the contact breaks.
    fn sure(&self, now: u64) -> bool {
        self.contact && now - self.since >= 1000
    }
}
/// Something the console is asked now and then, because it does not tell by itself.
#[derive(Default)]
struct Now(u64);
impl Now {
    fn and_every(&mut self, ms: u64, now: u64) -> bool {
        let due = now >= self.0;
        if due {
            self.0 = now + ms;
        }
        due
    }
}

/// The volume slider between two of its steps says now one, now the other. A single step counts when it stays, or else the bar
/// of the volume would come up again and again.
#[derive(Default)]
struct Slider {
    is: Option<u8>,
    next: (u8, u8),
}
impl Slider {
    /// Three looks, a third of a second while the screens are lit
    const STAYS: u8 = 3;
    fn read(&mut self, v: u8) -> u8 {
        let is = *self.is.get_or_insert(v);
        self.next = (v, if v == self.next.0 { self.next.1.saturating_add(1) } else { 1 });
        if v.abs_diff(is) > 1 || self.next.1 >= Self::STAYS {
            self.is = Some(v);
            return v;
        }
        is
    }
}

struct Life {
    ui: Ui,
    gfx: Gfx,
    /// What was known of the picture chip at the start, and whether it has stopped for good since
    stops: Stops,
    stopped: bool,
    here: Arc<Here>,
    gauge: Gauge,
    /// The one of the worker, -1 as long as it is not known
    core: i32,
    hand: Hand,
    input: Input,
    /// Closed
    lid: bool,
    plug: Plug,
    remote: crate::remote::Remote,
    lit: bool,
    wishes: Wishes,
    /// Changed, but not drawn yet, because it was dark or because the renderer spreads its work
    owed: Fresh,
    again: bool,
    /// Something has happened since the last frame.
    news: bool,
    /// Milliseconds: the last frame, and before what time nothing has to be done
    drawn_at: u64,
    rest_until: u64,
    lid_look: Now,
    sensor_retry: Option<(u8, u64)>,
    volume_look: Now,
    slider: Slider,
    battery_look: Now,
    trouble_look: Now,
    sound_look: Now,
    /// Troubles with pictures come with every frame; one line for all of them is enough.
    picture_log: Now,
    /// Milliseconds: the console was free to sleep until then
    could_sleep: u64,
    /// Troubles of the output that are in the log already
    told: [u32; 2],
    /// The same for the pictures of the screens that did not begin
    missed: u32,
    /// What was left of the memory when the log heard of it last
    short: u32,
    /// Bytes of the stacks nobody has touched, in builds with checks
    stacks: [i32; 7],
}
/// The screens that shall be lit
fn which(w: &Wishes) -> u8 {
    [(w.lights, lights::UPPER), (w.lower, lights::LOWER)].iter().map(|&(on, bit)| if on { bit } else { 0 }).sum()
}
impl Life {
    /// One time round. False: it is over.
    fn turn(&mut self, system: &mut System) -> bool {
        at(At::System);
        if !system.turn(&mut |system, what| self.told(system, what)) {
            return false;
        }
        at(At::Rules);
        crew::share();
        crew::give_way();
        count(&LOOK.heartbeat);
        let now = os::micros() / 1000;
        self.look(system, now);
        #[cfg(debug_assertions)]
        if let Some(i) = look::wish() {
            self.ui.want_too(i);
            self.news = true;
        }
        let (raw, tilting) = (system.input(), self.wishes.sensors & 1 != 0 && system.tilting());
        let input = self.hand.read(&raw, now, tilting);
        if let (true, (_, Some(toy))) = (tilting, self.ui.place()) {
            self.gauge.lean(toy, raw.gravity, input.tilt.0);
        }
        self.news |= hand::busy(&input, &self.input);
        self.gauge.hands(input.touched() & !self.input.touched() != 0, sys::worked(), os::micros());
        if !self.news && !self.again && now < self.rest_until {
            self.obey(system, now);
            // a button is felt within one picture; in the dark two are soon enough
            self.news = sys::wait(Who::Main, if self.lit || self.remote.listening() { 16 } else { 30 });
            self.gauge.starts();
            return true;
        }
        self.input = Input { dt: now.saturating_sub(self.drawn_at) as u32, ..input };
        self.drawn_at = now;
        #[cfg(debug_assertions)]
        crew::slower(0);
        self.wishes = spent::on(Part::Rules, || self.ui.frame(&self.input));
        look::show(self.ui.inside());
        self.measure(system);
        self.news = false;
        self.rest_until = now + u64::from(self.wishes.rest);
        let drawn = spent::on(Part::Orders, || self.draw(system));
        if drawn && system.lights.begins(which(&self.wishes)) {
            // the light comes on over the new picture, not over the one from before; the first wait may be over at once
            (0..2).for_each(|_| system.next_picture());
        }
        self.obey(system, now);
        if !drawn {
            self.news = sys::wait(Who::Main, 16);
            self.gauge.starts();
        }
        !self.wishes.quit
    }
    /// HOME or sleep, told from inside the system's own work: no files here, and no waiting for other threads but the output.
    fn told(&mut self, system: &mut System, what: Told) {
        at(At::Told);
        self.remote.close();
        match what {
            Told::Away => {
                #[cfg(feature = "wireless")]
                ft_table::wireless::radio::interrupt(ft_table::wireless::radio::Stop::Home);
                ft_table::pc::port::interrupt(true);
                self.ui.happened(Happened::Away);
                let since = os::micros();
                if !out::shut(1000) {
                    self.here.log("the sound did not close in time for HOME");
                }
                if system.home_ready() == lights::Outcome::Failed {
                    self.here.log("lights: both screens were not seen lit before HOME");
                }
                self.gauge.home(os::micros() - since);
                self.lights(system);
            }
            Told::Asleep => {
                #[cfg(feature = "wireless")]
                ft_table::wireless::radio::interrupt(ft_table::wireless::radio::Stop::Sleep);
                ft_table::pc::port::interrupt(false);
                self.ui.happened(Happened::Asleep);
                system.sleeps();
                self.lights(system);
                os::asleep();
            }
            Told::Back => {
                self.drawn_at = os::micros() / 1000;
                // the music goes on by itself only if the headphones are as they were
                self.look_at_plug(self.drawn_at);
                self.gfx.try_again();
                self.ui.happened(Happened::Back)
            }
            Told::Awake => {
                os::awake();
                self.ui.happened(Happened::Awake);
                // they are lit, and go dark again if the lid still counts as closed
                self.lid_look = Now::default();
            }
        }
        if matches!(what, Told::Away | Told::Asleep) {
            self.gfx.pause();
        } else {
            self.gfx.redraw();
        }
        self.news = true;
        #[cfg(debug_assertions)]
        look::AWAY.store(
            match what {
                Told::Away => 1,
                Told::Asleep => 2,
                Told::Back | Told::Awake => 0,
            },
            Relaxed,
        );
        self.gauge.back(sys::worked_now(), os::micros());
        at(At::System);
    }
    /// Asks the console what it does not tell by itself.
    fn look(&mut self, system: &System, now: u64) {
        if self.lid_look.and_every(100, now) {
            if let Some(lid) = system.lid_closed() {
                if lid != self.lid {
                    self.lid = lid;
                    if lid {
                        #[cfg(feature = "wireless")]
                        ft_table::wireless::radio::interrupt(ft_table::wireless::radio::Stop::Lid);
                        ft_table::pc::port::interrupt(false);
                    }
                    self.ui.happened(Happened::Lid(lid));
                    self.news = true;
                }
            }
        }
        self.look_at_plug(now);
        let enabled = self.wishes.headset_remote && self.plug.sure(now);
        self.news |= self.remote.poll(now, enabled, self.lid, &mut self.ui);
        if self.volume_look.and_every(if self.lit { 100 } else { 1000 }, now) {
            if let Some(v) = system.volume() {
                self.news |= self.here.set_volume(self.slider.read(v));
            }
        }
        if self.battery_look.and_every(10_000, now) {
            LOOK.free_bytes.store(sys::untouched(), Relaxed);
            if let Some(b) = system.battery() {
                self.news |= self.here.set_battery(b);
                self.gauge.battery(b, os::micros());
            }
        }
        if self.trouble_look.and_every(30_000, now) {
            self.troubles();
            self.stacks();
        }
        if self.sound_look.and_every(1000, now) {
            if let Some(at) = out::stuck() {
                self.here.log(&format!("sound: no answer from the console: {at}"));
            }
            if self.sound() {
                // the first line comes at once, before somebody switches off, and a trouble that stays does not fill the log
                self.sound_look = Now(now + 30_000);
            }
        }
    }
    fn look_at_plug(&mut self, now: u64) {
        // cut off: out, even if the contact is back already
        let cut = out::cut();
        if self.plug.look(sys::headset() && !cut, now) {
            self.ui.happened(Happened::Plug(self.plug.contact));
            self.news = true;
        }
        if cut {
            out::heard();
        }
    }
    /// The console as the player wishes it.
    fn obey(&mut self, system: &mut System, now: u64) {
        at(At::Console);
        let w = &self.wishes;
        // The DSP falls asleep before anybody is told, so the console may sleep only when the output is closed.
        if self.remote.listening() && (!w.headset_remote || self.ui.headset_target().is_none()) {
            self.remote.close();
        }
        let nap = self.lid && w.may_sleep && !self.remote.waiting(now);
        if nap && self.remote.listening() {
            self.remote.close();
        }
        if nap {
            out::close()
        }
        let may = nap && out::is_shut();
        system.may_sleep(may);
        // Who closes the lid and opens it again at once: the console may be on its way to sleep already, and would take the DSP
        // away from the output while it opens.
        if may {
            self.could_sleep = now
        } else if !nap && now >= self.could_sleep + 100 {
            out::open()
        }
        out::calm(self.lid || !w.lights || eye::changes());
        out::guard(w.pause_on_unplug && self.plug.sure(now));
        system.fast(w.fast);
        let sensors = w.sensors & 3;
        if self.sensor_retry.is_none_or(|(wanted, at)| wanted != sensors || now >= at) {
            if system.sensors(sensors) {
                self.sensor_retry = None;
            } else {
                if self.sensor_retry.is_none() {
                    self.here.log("motion: sensor change refused");
                }
                self.sensor_retry = Some((sensors, now + 1_000));
            }
        }
        self.lit = w.lights;
        system.light(which(w), now);
        self.lights(system);
    }
    fn lights(&self, system: &mut System) {
        if let Some(line) = system.lights.news() {
            self.here.log(&line);
        }
    }
    /// True if a picture was made and the screen has taken it.
    fn draw(&mut self, system: &System) -> bool {
        at(At::Pictures);
        let (new, gone) = self.ui.groups();
        self.gfx.groups(new, gone);
        self.gfx.uploads(self.ui.uploads());
        self.owed.top |= self.wishes.draw.top;
        self.owed.bottom |= self.wishes.draw.bottom;
        if !self.wishes.lights || !system.may_draw() {
            self.again = false;
            self.gauge.nothing(false);
            return false;
        }
        let (top, low) = self.ui.lists();
        let done = self.gfx.frame(top, low, self.owed, self.wishes.depth);
        if let Some(Lost { words, over }) = self.gfx.lost() {
            crash::chip(words);
            if over {
                self.last_words();
            }
        }
        self.owed = Fresh::default();
        self.again = done.again;
        let slow = done.cpu > 8_000 || done.chip > 16_000;
        if (done.refused > 0 || done.cut || slow) && self.picture_log.and_every(10_000, os::micros() / 1000) {
            let Done { refused, cpu, chip, .. } = done;
            let cut = if done.cut { ", list too long or no memory for it" } else { "" };
            self.here.log(&format!("pictures: {refused} refused{cut}, {cpu} us, chip {chip} us"));
        }
        if done.drawn {
            if core::mem::take(&mut self.stopped) {
                // it has come back: nothing to be careful about at the next start
                self.stops.write();
            }
            count(&LOOK.frames);
            at(At::Screen);
            self.gauge.waits();
            system.next_picture();
            let (page, thing) = self.ui.place();
            let (theme, _, reading) = self.ui.work();
            let on = self.wishes.rest == 0 || done.again;
            let key = (theme, page as u8, thing, self.wishes.depth > 0.0);
            self.gauge.picture(key, done.chip, sys::worked(), reading, on, os::micros());
        } else {
            self.gauge.nothing(done.again);
        }
        done.drawn
    }
    /// The numbers of this round, and now and then a new page of them for the card
    fn measure(&mut self, system: &System) {
        let now = os::micros();
        let ((_, songs, reading), (_, heard)) = (self.ui.work(), self.ui.inside());
        let (playing, format) = (heard.state, heard.format);
        let fast = self.wishes.fast;
        self.gauge.round(&Round { playing, format, songs, reading, lit: self.lit, lid: self.lid, fast }, now);
        if self.gauge.due(now) {
            self.measured(system);
        }
    }
    fn measured(&mut self, system: &System) {
        let least = [heap::least(), sys::chips_least()];
        let facts = Facts {
            is_new: system.about.is_new,
            installed: sys::installed(),
            least,
            core: crew::WORKER_CORE.load(Relaxed),
            lights: system.lights.tally(),
        };
        self.here.measured(self.gauge.page(&facts, os::micros()));
    }
    /// No picture will come any more. The music goes on, and the owner has to know what to do.
    fn last_words(&mut self) {
        let Stops { times, .. } = self.stops;
        Stops { plain: self.gfx.plainer(times > 0), times: times + 1 }.write();
        self.stopped = true;
        let (top, low) = self.ui.stopped();
        self.gfx.uploads(self.ui.uploads());
        self.gfx.by_hand(&top, &low);
        // the system may be gone with the chip and never answer: only now that the words are on the card and on the screens
        crash::busy(self.gfx.busy());
    }
    /// How much of every stack is still free: a stack that is too short writes into the memory of others, and nothing says so.
    fn stacks(&mut self) {
        if cfg!(debug_assertions) {
            let left = sys::stacks_left();
            if left != self.stacks {
                self.stacks = left;
                self.here.note(&format!("stacks: main, voice, feeder, cook, worker, film, camera never used {left:?}"));
            }
        }
    }
    /// Told when the least that was ever left has halved, below 2 MB for the first time.
    fn memory(&mut self) {
        #[cfg(debug_assertions)]
        {
            let [used, holes, n] = sys::heap();
            let (used, holes) = (used >> 10, holes >> 10);
            let (rest, least, chips) = (sys::untouched() >> 10, heap::least() >> 10, sys::chips_least() >> 10);
            let [large, whole, reach] = heap::large();
            let (whole, reach) = (whole >> 10, reach >> 10);
            self.here.note(&format!(
                "memory: {large} large {whole} KB in {reach}, small {used} KB, {n} holes with {holes} KB, \
                 rest {rest}, least {least}, chips {chips}"
            ));
        }
        let [rest, chips] = [heap::least(), sys::chips_least()];
        if rest.min(chips) < self.short / 2 {
            self.short = rest.min(chips);
            self.here.log(&format!("memory: only {} KB were left, {} KB for the chips", rest >> 10, chips >> 10));
        }
    }
    fn troubles(&mut self) {
        self.memory();
        // asked once, a little after the start
        if self.core < 0 {
            self.core = crew::WORKER_CORE.load(Relaxed);
            if self.core == 0 && self.here.console().new {
                self.here.log("the third core was refused, the worker shares the first");
            }
        }
        let missed = sys::beats_missed();
        // one or two at a time are the menu of Rosalina, which holds everybody up
        if missed >= self.missed + 10 {
            self.missed = missed;
            self.here.log(&format!("screens: {missed} pictures did not begin"));
        }
    }
    /// True if there was something to tell about the output.
    fn sound(&mut self) -> bool {
        let now = [&out::DRY, &out::AGAIN].map(|n| n.load(Relaxed));
        let [ndsp, csnd] = out::REFUSED.each_ref().map(|n| n.swap(0, Relaxed));
        let news = now != self.told || ndsp != 0 || csnd != 0;
        if news {
            self.told = now;
            let ([dry, again], longest) = (now, out::LONGEST.load(Relaxed));
            self.here.log(&format!(
                "sound: dry {dry}, reopened {again}, ndsp says {ndsp:x}, csnd {csnd:x}, longest wait for the dsp {longest} ms"
            ));
        }
        news
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_slider_between_two_steps_stands_still() {
        let mut s = Slider::default();
        assert_eq!(s.read(30), 30);
        for _ in 0..50 {
            assert_eq!([31, 31, 30].map(|v| s.read(v)), [30; 3]);
        }
        assert_eq!([31, 31, 31, 30].map(|v| s.read(v)), [30, 30, 31, 31], "a step that stays counts");
        assert_eq!([33, 34, 36, 0].map(|v| s.read(v)), [33, 33, 36, 0], "moved by hand it follows at once");
    }
    #[test]
    fn a_plug_counts_after_a_second() {
        let mut p = Plug::default();
        assert!(!p.look(false, 5) && !p.sure(5));
        assert!(p.look(true, 100) && !p.sure(100));
        assert!(!p.look(true, 1099) && !p.sure(1099));
        assert!(p.sure(1100));
        assert!(p.look(false, 1200) && !p.sure(1200));
        assert!(p.look(true, 1201) && !p.sure(2200) && p.sure(2201));
    }
}
