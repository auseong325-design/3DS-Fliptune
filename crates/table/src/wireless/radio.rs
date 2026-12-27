// SPDX-License-Identifier: GPL-3.0-only
//! The worker owns the connection. Only a copy of the view and hand decisions cross threads.
use super::{page_to_give, tape, Paper};
use crate::work::{Bench, Go, Job, Work};
use alloc::{format, string::String, sync::Arc};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use ft_base::{sync::Try, Error, Res};
use ft_drawer::{
    store::{Note, Place},
    tape::Tape,
};
use ft_link::handoff::{End, Offer, Parcel, Radio, State, Visit, FRAME, IDLE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Closed,
    Lid,
    Home,
    Sleep,
    Wireless,
    Lost,
    Third,
    Memory,
    File,
    Timeout,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peer {
    pub id: u32,
    pub model: u8,
}
impl Peer {
    pub fn name(self) -> String {
        let a = ["Red", "Mint", "Blue", "Pink", "Gold", "Soft", "Sky", "Sea"];
        let b = ["Moon", "Sun", "Rain", "Star", "Bell", "Leaf", "Bird", "Fox"];
        format!("{} {}", a[(self.id & 7) as usize], b[((self.id >> 3) & 7) as usize])
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    pub me: Peer,
    pub other: Option<Peer>,
    pub sending: State,
    pub taking: State,
    pub incoming: Option<Offer>,
    pub stop: Option<Stop>,
}

impl View {
    fn stopped(&mut self, why: Stop) {
        self.stop = Some(why);
        for s in [&mut self.sending, &mut self.taking] {
            if matches!(*s, State::Offered | State::Moving(..) | State::Saving) {
                *s = State::Stopped;
            }
        }
    }
}

pub enum Leaf {
    #[cfg(feature = "wireless")]
    Sample,
    Note(Note),
    Tape(Place, String),
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    Give,
    Take,
    Refuse,
}
struct Shared {
    epoch: u32,
    close: AtomicBool,
    view: Try<View>,
    hand: Try<Option<Hand>>,
}
pub struct Desk(Arc<Shared>);
impl Desk {
    pub fn look(&self) -> Option<View> {
        let mut view = self.0.view.get()?;
        // The worker can drop the visit on card removal without another step.
        if view.stop.is_none() && Arc::strong_count(&self.0) == 1 {
            view.stopped(self.0.interrupted().unwrap_or(Stop::File));
        }
        Some(*view)
    }
    pub fn touch(&self, hand: Hand) -> bool {
        if let Some(mut slot) = self.0.hand.get() {
            if slot.is_none() {
                *slot = Some(hand);
                return true;
            }
        }
        false
    }
    pub fn close(&self) {
        self.0.close.store(true, Release)
    }
}
impl Drop for Desk {
    fn drop(&mut self) {
        self.close()
    }
}

static EPOCH: AtomicU32 = AtomicU32::new(0);
/// HOME and lid callbacks never wait, call an IPC service or try to lock a job.
pub fn interrupt(why: Stop) {
    let reason = match why {
        Stop::Home => 1,
        Stop::Sleep => 2,
        _ => 3,
    };
    let _ = EPOCH.try_update(AcqRel, Acquire, |old| Some((old & !3).wrapping_add(4) | reason));
}
impl Shared {
    fn interrupted(&self) -> Option<Stop> {
        let now = EPOCH.load(Acquire);
        if now != self.epoch {
            return Some(match now & 3 {
                1 => Stop::Home,
                2 => Stop::Sleep,
                _ => Stop::Lid,
            });
        }
        self.close.load(Acquire).then_some(Stop::Closed)
    }
}

pub trait Device: Radio + Send {
    fn open(&mut self, host: bool, me: Peer) -> Result<(), Stop>;
    fn poll(&mut self) -> Result<bool, Stop>;
    fn close(&mut self);
}

struct Line<D> {
    radio: D,
    me: Peer,
    other: Option<Peer>,
    last: u32,
    now: u32,
    confirmed: bool,
    failure: Option<Stop>,
}
impl<D: Device> Line<D> {
    fn hello(&mut self) -> Res<()> {
        let mut b = [0; 13];
        b[..4].copy_from_slice(b"FTN1");
        b[4..8].copy_from_slice(&self.me.id.to_le_bytes());
        b[8..12].copy_from_slice(&self.other.map_or(0, |p| p.id).to_le_bytes());
        b[12] = self.me.model;
        self.send(&b)
    }
    fn hear(&mut self, b: &[u8]) -> Res<()> {
        if b.len() != 13 || b[12] > 5 {
            return Err(Error::Stopped);
        }
        let peer = Peer { id: u32::from_le_bytes(b[4..8].try_into().map_err(|_| Error::Short)?), model: b[12] };
        if peer.id == 0 || peer.id == self.me.id || self.other.is_some_and(|p| p != peer) {
            self.failure = Some(Stop::Third);
            return Err(Error::Stopped);
        }
        self.other = Some(peer);
        if b[8..12] == self.me.id.to_le_bytes() {
            self.confirmed = true;
            self.last = self.now;
        }
        Ok(())
    }
}
fn lost(e: Error) -> Stop {
    match e {
        Error::Io(-3) => Stop::Third,
        Error::Io(-1) => Stop::Wireless,
        _ => Stop::Lost,
    }
}
impl<D: Device> Radio for Line<D> {
    fn send(&mut self, b: &[u8]) -> Res<()> {
        self.radio.send(b).inspect_err(|e| self.failure = Some(lost(*e)))
    }
    fn receive(&mut self, b: &mut [u8; FRAME]) -> Res<usize> {
        let n = self.radio.receive(b).inspect_err(|e| self.failure = Some(lost(*e)))?;
        let data = b.get(..n).ok_or(Error::Short)?;
        if data.starts_with(b"FTN1") {
            self.hear(data)?;
            return Ok(0);
        }
        Ok(n)
    }
}

struct Trip<D: Device> {
    shared: Arc<Shared>,
    host: bool,
    #[cfg(feature = "wireless")]
    instrument: bool,
    start: Option<u32>,
    leaf: Option<Leaf>,
    gift: Option<Parcel>,
    open: bool,
    line: Line<D>,
    paired: bool,
    checked: Option<u32>,
    hello: Option<u32>,
    link: Option<Visit>,
    pending: Option<Paper>,
    end: Option<Stop>,
}
pub fn begin<D: Device + 'static>(radio: D, host: bool, me: Peer, leaf: Option<Leaf>) -> (Desk, Work) {
    let view = View { me, other: None, sending: State::Empty, taking: State::Empty, incoming: None, stop: None };
    let shared = Arc::new(Shared {
        epoch: EPOCH.load(Acquire),
        close: AtomicBool::new(false),
        view: Try::new(view),
        hand: Try::new(None),
    });
    let line = Line { radio, me, other: None, last: 0, now: 0, confirmed: false, failure: None };
    let trip = Trip {
        shared: shared.clone(),
        host,
        start: None,
        #[cfg(feature = "wireless")]
        instrument: matches!(leaf, Some(Leaf::Sample)),
        leaf,
        gift: None,
        open: false,
        line,
        paired: false,
        checked: None,
        hello: None,
        link: None,
        pending: None,
        end: None,
    };
    // Card removal must close the radio on its owning worker. An uncommitted
    // offer belongs to this visit only. The journal owns any committed paper.
    (Desk(shared), Work::read(trip))
}
impl<D: Device> Trip<D> {
    fn shut(&mut self) {
        if core::mem::take(&mut self.open) {
            self.line.radio.close()
        }
    }
    fn turn(&mut self, b: &Bench) -> Result<u32, Stop> {
        let now = b.now;
        self.line.now = now;
        if self.link.is_none() && now.wrapping_sub(*self.start.get_or_insert(now)) >= IDLE {
            return Err(Stop::Timeout);
        }
        if self.leaf.is_some() {
            let Some(card) = b.reading() else { return Ok(100) };
            let parcel = match self.leaf.take() {
                #[cfg(feature = "wireless")]
                Some(Leaf::Sample) => super::check::sample(self.line.me),
                Some(Leaf::Note(n)) => page_to_give(card, &n),
                // Tape::open may try journal recovery. Only the shell mender may do that on a read turn.
                Some(Leaf::Tape(place, name)) => {
                    ft_base::files::guarded(card, &|| false, |card| Tape::open(card, place, &name).and_then(tape))
                        .unwrap_or(Err(Error::Stopped))
                }
                None => return Err(Stop::File),
            };
            self.gift = Some(parcel.map_err(|e| if e == Error::NoMemory { Stop::Memory } else { Stop::File })?);
            return Ok(1);
        }
        if !self.open {
            self.line.radio.open(self.host, self.line.me)?;
            self.open = true;
            return Ok(1);
        }
        if self.checked.is_none_or(|t| now.wrapping_sub(t) >= if self.paired { 1000 } else { 400 }) {
            self.checked = Some(now);
            let pair = self.line.radio.poll()?;
            if !pair {
                if self.paired {
                    return Err(Stop::Lost);
                }
                return Ok(400);
            }
            if !self.paired {
                self.line.last = now
            }
            self.paired = true;
        }
        if !self.paired {
            return Ok(40);
        }
        if now.wrapping_sub(self.line.last) >= 25000 {
            return Err(Stop::Lost);
        }
        if self.hello.is_none_or(|t| now.wrapping_sub(t) >= if self.link.is_some() { 1000 } else { 200 }) {
            self.hello = Some(now);
            self.line.hello().map_err(lost)?;
        }
        if self.link.is_none() {
            self.line.receive(&mut [0; FRAME]).map_err(|e| self.line.failure.unwrap_or(lost(e)))?;
            if self.line.confirmed {
                let peer = self.line.other.ok_or(Stop::Lost)?;
                self.link = Some(Visit::new(self.line.me.id, peer.id, now).map_err(|_| Stop::Lost)?);
                self.hello = None;
            }
            return Ok(20);
        }
        let Some(v) = &mut self.link else { return Err(Stop::Lost) };
        let hand = self.shared.hand.get().and_then(|mut h| h.take());
        match hand {
            Some(Hand::Give) => {
                if let Some(p) = self.gift.take() {
                    v.give(p, now).map_err(|_| Stop::File)?
                }
            }
            Some(h) if v.taking() == State::Offered => {
                let _ = v.decide(h == Hand::Take, now);
            }
            _ => {}
        }
        v.step(&mut self.line, now);
        if let Some(end) = v.end() {
            return Err(match end {
                End::Timeout => Stop::Timeout,
                End::Radio => self.line.failure.unwrap_or(Stop::Lost),
                End::Peer | End::Cancel => Stop::Closed,
            });
        }
        if let Some(p) = v.collect() {
            #[cfg(feature = "wireless")]
            if self.instrument {
                let expected = super::check::sample(self.line.other.ok_or(Stop::Lost)?).map_err(|_| Stop::Memory)?;
                if expected.kind() != p.kind() || expected.bytes() != p.bytes() {
                    v.saved(false, now);
                    return Ok(1);
                }
            }
            match Paper::read(p) {
                Ok(p) => self.pending = Some(p),
                Err(_) => v.saved(false, now),
            }
            return Ok(1);
        }
        if let Some(p) = &self.pending {
            let allowed = || self.shared.interrupted().is_none();
            if let Some(result) = p.put_while(b, &allowed) {
                self.pending = None;
                v.saved(result.is_ok(), now);
                return Ok(1);
            }
        }
        let moving = |s| matches!(s, State::Moving(..));
        Ok(if moving(v.sending()) || moving(v.taking()) { 4 } else { 50 })
    }
}
impl<D: Device> Drop for Trip<D> {
    fn drop(&mut self) {
        self.shut()
    }
}
impl<D: Device> Job for Trip<D> {
    fn step(&mut self, b: &Bench) -> Go {
        let stop = self.end.or_else(|| self.shared.interrupted()).or(b.hurry.then_some(Stop::Closed));
        let result = match stop {
            Some(s) => Err(s),
            None => self.turn(b),
        };
        if let Err(s) = result {
            if s == Stop::Closed && self.open && !b.hurry {
                if let Some(v) = &mut self.link {
                    v.cancel(&mut self.line)
                }
            }
            self.shut();
            self.end = Some(s);
        }
        if let Some(mut state) = self.shared.view.get() {
            if let Some(v) = &self.link {
                state.other = self.line.other;
                state.sending = v.sending();
                state.taking = v.taking();
                state.incoming = v.incoming();
            }
            if let Some(why) = self.end {
                state.stopped(why);
            }
        } else if self.end.is_some() && !b.hurry {
            return Go::Wait(1);
        }
        result.map_or(Go::Over, Go::Wait)
    }
}
