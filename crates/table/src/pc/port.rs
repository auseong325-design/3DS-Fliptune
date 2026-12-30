// SPDX-License-Identifier: GPL-3.0-only
//! The two ends of the cable. Only the worker ever holds a socket or a file.
use alloc::{string::String, sync::Arc, vec::Vec};
use core::{
    net::Ipv4Addr,
    sync::atomic::{AtomicBool, AtomicU32, Ordering::*},
};
use ft_base::{
    sync::{fifo, Rx, Try, Tx},
    Date,
};
use ft_link::{End, Key, Phase, SetupPhase, SetupRequest, SetupView, Status, View};
use ft_view::{
    work::{Bench, Go, Job},
    Intent,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Stop {
    #[default]
    Reading,
    Ready,
    Home,
    Card,
    Damaged,
    Full,
    Address,
    Waiting,
    End(End),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub setup: Option<SetupView>,
    pub phase: Phase,
    pub local: Ipv4Addr,
    pub peer: Ipv4Addr,
    pub file: String,
    pub recent: Vec<String>,
    pub done: u32,
    pub total: u32,
    pub speed: u32,
    pub last: Option<Status>,
    pub manual: bool,
    pub stop: Stop,
}
impl Default for State {
    fn default() -> Self {
        Self {
            setup: None,
            phase: Phase::Ended,
            local: Ipv4Addr::UNSPECIFIED,
            peer: Ipv4Addr::UNSPECIFIED,
            file: String::new(),
            recent: Vec::new(),
            done: 0,
            total: 0,
            speed: 0,
            last: None,
            manual: false,
            stop: Stop::Reading,
        }
    }
}
impl State {
    pub fn transfer(&self) -> bool {
        matches!(self.phase, Phase::Matching | Phase::Receiving | Phase::Sending)
    }
    pub fn linked(&self) -> bool {
        matches!(self.phase, Phase::Connected | Phase::Listing) || self.transfer()
    }
}
#[derive(Clone, Default)]
pub struct Local {
    pub state: u8,
    pub repeat: u8,
    pub shuffle: bool,
    pub ms: u32,
    pub len: u32,
    pub title: String,
    pub artist: String,
    pub path: String,
    pub theme: i32,
}
#[derive(Clone, Default, PartialEq)]
pub struct Resume {
    pub when: u32,
    pub path: String,
    pub title: String,
    pub at: u32,
}
pub enum News {
    Do(Intent),
    Track(String, bool),
    Resume(Resume),
    Changed,
    Hello(String),
    Play(u8, u8, u8, u32, u32, u8),
    Song(u8, String, String, String),
    Lyrics(Vec<(u32, String)>),
    Cover(Vec<u8>),
    Note(String, bool),
    Bye,
}
pub struct Cable {
    selected: AtomicU32,
    confirmed: AtomicU32,
    pub state: Try<State>,
    pub local: Try<Local>,
    pub address: Try<Option<String>>,
    pub stop: AtomicBool,
    pub cancel: AtomicBool,
    epoch: u32,
}
pub struct Desk {
    pub cable: Arc<Cable>,
    pub news: Rx<News>,
    pub keys: Tx<Key>,
}
pub struct Worker {
    pub setup: Option<SetupRequest>,
    pub cable: Arc<Cable>,
    pub news: Tx<News>,
    pub keys: Rx<Key>,
    pub date: Date,
}
static WAITING: Try<Option<Worker>> = Try::new(None);
static EPOCH: AtomicU32 = AtomicU32::new(0);
/// Called by the app before telling the page it went away. No waits, even at HOME.
pub fn interrupt(home: bool) {
    EPOCH.try_update(AcqRel, Acquire, |v| Some((v & !1).wrapping_add(2) | home as u32)).ok();
}
pub fn take() -> Option<Worker> {
    WAITING.get()?.take()
}
pub fn cable() -> (Desk, Worker) {
    let (news, read) = fifo(64);
    let (keys, key) = fifo(24);
    let c = Arc::new(Cable {
        selected: AtomicU32::new(0),
        confirmed: AtomicU32::new(0),
        state: Try::new(State::default()),
        local: Try::new(Local::default()),
        address: Try::new(None),
        stop: AtomicBool::new(false),
        cancel: AtomicBool::new(false),
        epoch: EPOCH.load(Acquire),
    });
    (
        Desk { cable: c.clone(), news: read, keys },
        Worker { setup: None, cable: c, news, keys: key, date: Date::default() },
    )
}
impl Cable {
    pub fn choose(&self, ip: Ipv4Addr) -> bool {
        self.interrupted().is_none()
            && self.state.get().is_some_and(|s| {
                s.phase == Phase::Discovery
                    && s.setup
                        .as_ref()
                        .is_some_and(|v| !v.qr && v.phase == SetupPhase::Searching && v.peers.contains(&ip))
            })
            && self.selected.compare_exchange(0, ip.into(), AcqRel, Acquire).is_ok()
    }
    pub fn confirm(&self, code: u32) -> bool {
        code < 1_000_000
            && self.interrupted().is_none()
            && self.state.get().is_some_and(|s| {
                s.phase == Phase::SignIn
                    && s.setup.as_ref().is_some_and(|v| !v.qr && v.phase == SetupPhase::Compare(code))
            })
            && self.confirmed.compare_exchange(0, code + 1, AcqRel, Acquire).is_ok()
    }
    pub fn selection(&self) -> Option<Ipv4Addr> {
        match self.selected.swap(0, AcqRel) {
            0 => None,
            n => Some(n.into()),
        }
    }
    pub fn confirmation(&self) -> Option<u32> {
        self.confirmed.swap(0, AcqRel).checked_sub(1)
    }
    pub fn enrolling(&self, local: Ipv4Addr, peer: Ipv4Addr, setup: &SetupView) {
        if let Some(mut s) = self.state.get() {
            s.phase = match setup.phase {
                SetupPhase::Searching => Phase::Discovery,
                SetupPhase::Contacting => Phase::Connecting,
                _ => Phase::SignIn,
            };
            s.local = local;
            s.peer = peer;
            s.stop = Stop::Waiting;
            if s.setup.as_ref() != Some(setup) {
                s.setup = Some(setup.clone());
            }
        }
    }
    pub fn interrupted(&self) -> Option<Stop> {
        let e = EPOCH.load(Acquire);
        if e != self.epoch {
            Some(if e & 1 == 1 { Stop::Home } else { Stop::End(End::Lid) })
        } else if self.stop.load(Acquire) {
            Some(Stop::End(End::Closed))
        } else {
            None
        }
    }
    pub fn finish(&self, why: Stop) -> bool {
        let Some(mut s) = self.state.get() else { return false };
        s.stop = why;
        s.phase = Phase::Ended;
        true
    }
    pub fn show(&self, v: &View, manual: bool) {
        if let Some(mut s) = self.state.get() {
            s.setup = None;
            if s.phase != v.phase && v.phase != Phase::Ended {
                s.stop = Stop::Waiting
            }
            // A small file can arrive between two polls of the screen.
            if s.transfer()
                && v.phase == Phase::Connected
                && v.last_transfer == Some(Status::OkStatus)
                && !s.file.is_empty()
            {
                let file = s.file.clone();
                s.recent.retain(|n| n != &file);
                s.recent.insert(0, file);
                s.recent.truncate(3);
            }
            s.phase = v.phase;
            s.local = v.local;
            s.peer = v.peer;
            if v.phase != Phase::Ended && s.transfer() {
                s.file.clone_from(&v.file)
            }
            s.done = v.done;
            s.total = v.total;
            s.speed = v.bytes_per_second;
            s.last = v.last_transfer;
            s.manual = manual;
            if let Some(e) = v.end {
                s.stop = Stop::End(e)
            }
        }
    }
}
/// A page job wakes the worker even if no card or screen work was due.
pub struct Start(pub Option<Worker>);
impl Job for Start {
    fn step(&mut self, b: &Bench) -> Go {
        let Some(w) = self.0.as_mut() else { return Go::Over };
        if b.hurry || w.cable.interrupted().is_some() {
            return Go::Over;
        }
        let Some(mut slot) = WAITING.get() else { return Go::Wait(5) };
        w.date = b.date;
        *slot = self.0.take();
        Go::Over
    }
}
