// SPDX-License-Identifier: GPL-3.0-only
//! The engine and the rules of listening without screens and library: to find out on which side a fault lies, and to have
//! something to test before the rest is there. A: on and off, R and L: next and previous, X: mixed, Y: repeat, a finger on
//! the lower screen: to that part of the song.
use crate::world::{Face, Make, Parts, World};
use ft_base::{files, Files, Res};
use ft_draw::{Group, List, Upload};
use ft_dsp::Rate;
use ft_engine::{engine, Config, Control, Decoders, Event, Now, Opener, State, Track};
use ft_media::Demux;
use ft_play::{Act, Ask, Fact, Origin, Player, Queue, Repeat};
use ft_shell::{Happened, Os, Wishes};
use ft_view::{Fresh, Input, Intent, Keys};
use std::sync::Arc;

struct Songs(Arc<World>);
impl Opener for Songs {
    fn open(&mut self, t: &Track) -> Res<Box<dyn Demux>> {
        ft_media::open(self.0.card.open(&t.path)?, files::name(&t.path))
    }
}
/// `start`: begin with the first song at once
pub fn make(paths: Vec<Arc<str>>, start: bool) -> Make {
    Arc::new(move |w: Arc<World>, decoders: Box<dyn Decoders>, out: Rate| {
        let new = w.setup.costs.new;
        let c = Config { packed: if new { 10 << 20 } else { 3 << 20 }, ready_ms: 1500, start_ms: 250, out };
        let e = engine(&c, Box::new(Songs(w.clone())), decoders, w.wake())?;
        let mut face = Bare {
            os: w,
            control: e.control,
            player: Player::new(Queue::new(1)),
            paths: paths.clone(),
            keys: Keys::default(),
            touched: false,
            lights: true,
            may_sleep: true,
            on: 0,
        };
        let songs = (0..paths.len() as u32).collect();
        face.ask(Ask::Start { songs, at: 0, from: Origin::Songs });
        if !start {
            face.ask(Ask::Pause);
        }
        Ok(Parts { face: Box::new(face), feeder: e.feeder, cook: e.cook, voice: e.voice, worker: None })
    })
}
struct Bare {
    os: Arc<World>,
    control: Control,
    player: Player,
    paths: Vec<Arc<str>>,
    keys: Keys,
    touched: bool,
    lights: bool,
    may_sleep: bool,
    on: u32,
}
impl Bare {
    fn ms(&self) -> u64 {
        self.os.micros() / 1000
    }
    fn ask(&mut self, a: Ask) {
        self.os.say(format!("{a:?}"));
        let (now, mut acts) = (self.ms(), vec![]);
        self.player.ask(now, a, &mut acts);
        self.act(acts);
    }
    fn fact(&mut self, f: Fact) {
        let (now, mut acts) = (self.ms(), vec![]);
        self.player.fact(now, f, &mut acts);
        self.act(acts);
    }
    fn act(&mut self, acts: Vec<Act>) {
        let track =
            |id: u32| Track { id, path: self.paths[id as usize].clone(), part: None, gain: 1.0, measure: false };
        for a in acts {
            self.os.say(format!("{a:?}"));
            match a {
                Act::Play { id, from_ms, run } => {
                    self.on = id;
                    self.control.play(track(id), from_ms, run);
                }
                Act::Follow(id) => self.control.follow(id.map(track)),
                Act::Pause => self.control.pause(),
                Act::Resume => self.control.resume(),
                Act::Cut => self.control.cut(),
                Act::Seek(ms) => self.control.seek(ms),
                Act::Stop => self.control.stop(),
                Act::Ab(p) => self.control.ab(p),
                Act::Fade(v, _) => self.control.volume(v),
                Act::MaySleep(on) => self.may_sleep = on,
                Act::Lights(on) => self.lights = on,
                Act::Save | Act::Tell(_) => {}
            }
        }
    }
    fn news(&mut self) {
        while let Some(e) = self.control.poll() {
            self.os.say(format!("{e:?}"));
            match e {
                Event::Began { id } => {
                    self.on = id;
                    self.fact(Fact::Began(id));
                }
                Event::Finished { id } => self.fact(Fact::Finished(id)),
                Event::Failed { id, .. } => self.fact(Fact::Failed(id)),
                Event::Length { .. } | Event::Loud { .. } | Event::Dry { .. } => {}
            }
        }
        let n = self.control.now();
        self.fact(Fact::At { ms: n.ms, len_ms: n.len_ms });
    }
}
impl Face for Bare {
    fn wants(&mut self, i: Intent) {
        if let Intent::PlayAll(_, mixed) = i {
            self.ask(Ask::Shuffle(mixed));
            self.ask(Ask::Go(0));
        }
    }
    fn frame(&mut self, i: &Input) -> Wishes {
        self.news();
        let now = |k: Keys| i.keys.has(k) && !self.keys.has(k);
        let (a, r, l, x, y) = (now(Keys::A), now(Keys::R), now(Keys::L), now(Keys::X), now(Keys::Y));
        self.keys = i.keys;
        if a {
            self.ask(Ask::Toggle);
        }
        if r {
            self.ask(Ask::Next);
        }
        if l {
            self.ask(Ask::Prev);
        }
        if x {
            self.ask(Ask::Shuffle(!self.player.queue.shuffle()));
        }
        if y {
            self.ask(Ask::Repeat(match self.player.queue.repeat() {
                Repeat::Off => Repeat::All,
                Repeat::All => Repeat::One,
                Repeat::One => Repeat::Off,
            }));
        }
        if let (Some((x, _)), false) = (i.touch, self.touched) {
            let len = self.control.now().len_ms;
            self.ask(Ask::Seek((x / 320.0 * len as f32) as u32));
        }
        self.touched = i.touch.is_some();
        let rest = if self.control.now().state == State::Playing { 1000 } else { u32::MAX };
        Wishes {
            draw: Fresh::default(),
            may_sleep: self.may_sleep,
            lights: self.lights,
            rest: self.player.due(self.ms()).map_or(rest, |d| rest.min(d)),
            ..Default::default()
        }
    }
    fn happened(&mut self, h: Happened) {
        self.fact(match h {
            Happened::Lid(closed) => Fact::Lid(closed),
            Happened::Plug(on) => Fact::Plug(on),
            Happened::Away => Fact::Away,
            Happened::Back => Fact::Back,
            Happened::Asleep => Fact::Asleep,
            Happened::Awake => Fact::Awake,
            Happened::Closing => return,
        });
    }
    fn now(&self) -> Now {
        self.control.now()
    }
    fn playing(&self) -> bool {
        self.player.playing()
    }
    fn title(&self) -> &str {
        files::stem(files::name(&self.paths[self.on as usize]))
    }
    fn lists(&self) -> Option<(&List, &List)> {
        None
    }
    fn uploads(&mut self) -> Vec<Upload> {
        vec![]
    }
    fn groups(&mut self) -> (Vec<(u16, Group)>, Vec<u16>) {
        (vec![], vec![])
    }
}
