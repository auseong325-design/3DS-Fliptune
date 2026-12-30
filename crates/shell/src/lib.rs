// SPDX-License-Identifier: GPL-3.0-only
//! The whole player, except for the few things only a console can do. Those come in through `Os`; `app/` brings a 3DS,
//! `tools/desk` a made-up one.
//!
//! Who does what, and in which thread:
//!   Ui      (main)     input, rules, screens, orders to the engine. Never touches the card.
//!   Feeder, Cook, Voice (ft-engine)
//!   Worker  (lowest)   everything else that takes time: assets, library, covers, search, saving
#![cfg_attr(not(test), no_std)]
extern crate alloc;
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use ft_base::{sync::fifo, Date, Files, Res};
use ft_draw::Room;
use ft_engine::{Config, Cook, Decoders, Feeder, Voice, Wake};
use ft_view::{Fresh, Setting};
use state::State;

mod bell;
mod books;
mod changes;
pub mod cinema;
mod clock;
mod covers;
mod drawn;
mod edits;
mod encore;
mod jackets;
mod kept;
mod model;
mod packs;
mod paper;
mod search;
pub mod senses;
pub mod share;
mod sleeves;
mod song;
mod state;
mod stuck;
#[cfg(test)]
mod tests;
mod trade;
mod ui;
mod voice;
mod words;
mod worker;

pub use ft_play::HeadsetKey;
pub use ft_text::charset::console_language;
pub use ft_text::tongue::of_console;
pub use packs::words;
pub use ui::{Kept, Ui};
pub use worker::Worker;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Console {
    /// New 3DS, New 2DS XL
    pub new: bool,
    /// As the system counts its models, see `Status::model`; any other number is one that is not known
    pub model: u8,
    /// No depth: the 2DS ones
    pub flat: bool,
    pub lid: bool,
    /// The language it is set to, by its number in the settings: `Setting::Language` 0
    pub language: i32,
    /// Bytes the app may use altogether at the start, ordinary memory
    pub memory: usize,
}
impl Console {
    /// The number for `Status::model`: one that is not known counts as an XL of its kind.
    fn model(&self) -> u8 {
        match self.model {
            0..=5 => self.model,
            _ if self.new => 4,
            _ => 1,
        }
    }
}
/// What the player needs from the console. May be called from any thread; nothing here waits, except the files.
pub trait Os: Send + Sync {
    #[cfg(test)]
    fn write_checked(&self) {}
    fn microphone(&self) -> Option<Box<dyn senses::Microphone>> {
        None
    }
    /// Nothing is opened before it is told to look.
    fn camera(&self) -> Option<Box<dyn senses::Camera>> {
        None
    }
    fn projector(&self) -> Option<Box<dyn cinema::Projector>> {
        None
    }
    /// A decoder for a still out of a film, unless a film is on (`ft_view::work::Lens`)
    fn lens(&self) -> Option<Box<dyn ft_view::work::Lens>> {
        None
    }
    fn console(&self) -> Console;
    fn card(&self) -> &dyn Files;
    /// Files inside the app: `/fonts/…`, `/assets/…`, `/sounds/…`
    fn rom(&self) -> &dyn Files;
    /// Microseconds, only ever grows, stands still while the console sleeps
    fn micros(&self) -> u64;
    /// Bytes of ordinary memory that are free, or fewer
    fn memory(&self) -> usize {
        usize::MAX
    }
    fn date(&self) -> Date;
    /// 0 to 5, charging
    fn battery(&self) -> (u8, bool);
    fn wake(&self) -> Arc<dyn Wake>;
    /// Wakes the thread of the worker
    fn wake_worker(&self);
    /// Room for a file of so many bytes in the memory of the picture chip. `None`: none left, ordinary memory will do.
    fn room(&self, _bytes: usize) -> Option<Box<dyn Room>> {
        None
    }
    /// Lets less important threads work for a moment.
    fn pause(&self) {}
    /// The volume slider, 0 to 63
    fn volume(&self) -> u8 {
        63
    }
    /// One line for the trouble log. Kept in memory until the worker finds time to write it.
    fn log(&self, line: &str);
    /// Takes the lines kept so far, oldest first, each ending with a line break. The worker puts them behind `trouble.log`.
    fn logged(&self) -> String {
        String::new()
    }
    /// Takes the newest page of numbers about this run, if there is a new one. In `measured.log` it takes the place of the last.
    fn measured(&self) -> String {
        String::new()
    }
}
/// What the main thread has to do with the console after a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wishes {
    /// Pictures that changed and have to be drawn
    pub draw: Fresh,
    /// May the console sleep when the lid is closed?
    pub may_sleep: bool,
    /// Arm the output's fast mute as soon as the headphone contact is steady.
    pub pause_on_unplug: bool,
    /// The owner's opt-in. The console decides when the microphone is available.
    pub headset_remote: bool,
    /// Light of the screens; `lower` is off by itself while a saver is up
    pub lights: bool,
    pub lower: bool,
    /// The faster clock of the New ones: for heavy files, and while somebody is at it
    pub fast: bool,
    /// Sensors to run: 1 tilt, 2 turning, 4 microphone
    pub sensors: u8,
    /// Strength of the depth, 0 to 1 (the slider times the setting)
    pub depth: f32,
    /// Nothing has to be drawn or asked for so many milliseconds unless a button is touched
    pub rest: u32,
    pub quit: bool,
}
/// What the system tells the main thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Happened {
    Lid(bool),
    Plug(bool),
    /// HOME takes the screen; the sound output and every shared service have to be given back within this call
    Away,
    Back,
    Asleep,
    Awake,
    /// The system wants the app to end: save what is quick to save
    Closing,
}
pub struct Player {
    pub ui: Ui,
    pub worker: Worker,
    pub feeder: Feeder,
    pub cook: Cook,
    pub voice: Voice,
}
/// Reads the last session (a few KB) and is ready to play before anything else is loaded.
pub fn start(os: Arc<dyn Os>, decoders: Box<dyn Decoders>, out: ft_dsp::Rate) -> Res<Player> {
    let console = os.console();
    let (state, slots) = State::load(os.card());
    let ended_badly = paper::ended_badly(os.card());
    let config =
        Config { packed: packed(if console.new { 10 << 20 } else { 3 << 20 }), ready_ms: 1_500, start_ms: 200, out };
    let e = ft_engine::engine(&config, Box::new(song::Door::new(os.clone())), decoders, os.wake())?;
    let shared = Arc::new(trade::Shared::new());
    let (orders_tx, orders) = fifo(64);
    let (news_tx, news) = fifo(16);
    let to = trade::Out::new(news_tx, os.wake());
    let queue = state.last.is_some().then(|| state.queue.clone());
    let worker = Worker::new(os.clone(), shared.clone(), orders, to, paper::Paper::new(slots), queue);
    let ends =
        ui::Ends { shared, orders: orders_tx, news, control: e.control, packed: config.packed, rate: out.f64() as f32 };
    let ui = Ui::new(os, state, ends, ended_badly);
    Ok(Player { ui, worker, feeder: e.feeder, cook: e.cook, voice: e.voice })
}
/// So much of the memory for packed music as there is in one piece.
fn packed(most: usize) -> usize {
    let mut n = most;
    while n > 512 << 10 && Vec::<u8>::new().try_reserve_exact(n).is_err() {
        n /= 2;
    }
    n
}
/// The output that the owner has chosen (`Setting::Output`), to be asked before `start`: true = the wide one.
pub fn wide(card: &dyn Files) -> bool {
    State::load(card).0.settings.get(Setting::Output) == 1
}
/// More work than this (see `song::cost`) needs the faster clock of the New ones.
const FAST: u8 = 55;
/// Above it an old one has too little left for everything else: it is said before the sound skips.
const MUCH: u8 = 85;
