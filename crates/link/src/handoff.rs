// SPDX-License-Identifier: MIT
//! A single visit between two consoles. One independent offer in each direction.
//! The radio binds a single peer and exchanges fresh visit numbers before use.
//! SHA-256 detects damage. Neither the checksum nor the visit numbers identify a person.
use crate::hash::Hash;
use alloc::vec::Vec;
use ft_base::{Error, Res};

pub const LIMIT: usize = 1 << 20;
pub const IDLE: u32 = 30 * 60 * 1000;
const RETRY: u32 = 240;
const PIECE: usize = 1024;
const HEAD: usize = 15;
pub const FRAME: usize = HEAD + PIECE;
const MAGIC: &[u8; 4] = b"FTP1";
const BAD: Error = Error::Bad("handoff");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Note = 1,
    Sticky,
    Ink,
    Drawing,
    Diary,
    Tape,
}
impl Kind {
    fn read(v: u8) -> Option<Self> {
        [Self::Note, Self::Sticky, Self::Ink, Self::Drawing, Self::Diary, Self::Tape]
            .into_iter()
            .find(|&k| k as u8 == v)
    }
    fn accepts(self, n: usize) -> bool {
        let max = match self {
            Self::Note => 65536,
            Self::Sticky => 201,
            Self::Tape => 256 << 10,
            _ => LIMIT,
        };
        n != 0 && n <= max
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub kind: Kind,
    pub size: usize,
    sum: [u8; 32],
}
impl Offer {
    fn read(b: &[u8]) -> Option<Self> {
        if b.len() != 37 {
            return None;
        }
        let kind = Kind::read(b[0])?;
        let size = u32::from_le_bytes(b[1..5].try_into().ok()?) as usize;
        kind.accepts(size).then_some(Self { kind, size, sum: b[5..].try_into().ok()? })
    }
    fn pieces(self) -> u16 {
        self.size.div_ceil(PIECE) as u16
    }
}
/// The worker prepares one page, with no card name or other attachments.
pub struct Parcel {
    offer: Offer,
    body: Vec<u8>,
}
impl Parcel {
    pub fn new(kind: Kind, body: Vec<u8>) -> Res<Self> {
        if !kind.accepts(body.len()) {
            return Err(BAD);
        }
        Ok(Self { offer: Offer { kind, size: body.len(), sum: crate::hash::digest(&body) }, body })
    }
    pub fn kind(&self) -> Kind {
        self.offer.kind
    }
    pub fn bytes(&self) -> &[u8] {
        &self.body
    }
}

/// A busy send may simply discard a frame. Errors mean the visit must end.
pub trait Radio {
    fn send(&mut self, frame: &[u8]) -> Res<()>;
    fn receive(&mut self, frame: &mut [u8; FRAME]) -> Res<usize>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Empty,
    Offered,
    Moving(u16, u16),
    Saving,
    Done,
    Refused,
    Failed,
    Stopped,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Cancel,
    Peer,
    Timeout,
    Radio,
}

const OFFER: u8 = 1;
const DATA: u8 = 2;
const NEXT: u8 = 3;
const SAVED: u8 = 4;
const NO: u8 = 5;
const FAIL: u8 = 6;
const STOP: u8 = 7;

pub struct Visit {
    local: u32,
    peer: u32,
    last: u32,
    end: Option<End>,
    out: Option<Parcel>,
    sending: State,
    sent: Option<u32>,
    incoming: Option<Offer>,
    taking: State,
    body: Vec<u8>,
    sum: Hash,
    reply: bool,
}

impl Visit {
    pub fn new(local: u32, peer: u32, now: u32) -> Res<Self> {
        if local == peer || local == 0 || peer == 0 {
            return Err(BAD);
        }
        Ok(Self {
            local,
            peer,
            last: now,
            end: None,
            out: None,
            sending: State::Empty,
            sent: None,
            incoming: None,
            taking: State::Empty,
            body: Vec::new(),
            sum: Hash::new(),
            reply: false,
        })
    }
    pub fn end(&self) -> Option<End> {
        self.end
    }
    pub fn sending(&self) -> State {
        self.sending
    }
    pub fn taking(&self) -> State {
        self.taking
    }
    pub fn incoming(&self) -> Option<Offer> {
        self.incoming
    }
    pub fn give(&mut self, parcel: Parcel, now: u32) -> Res<()> {
        if self.end.is_some() || self.sending != State::Empty {
            return Err(BAD);
        }
        self.out = Some(parcel);
        self.sending = State::Offered;
        self.last = now;
        Ok(())
    }
    /// Only a local decision can start collecting bytes.
    pub fn decide(&mut self, take: bool, now: u32) -> Res<()> {
        if self.end.is_some() || self.taking != State::Offered {
            return Err(BAD);
        }
        let offer = self.incoming.ok_or(BAD)?;
        self.last = now;
        self.reply = true;
        self.taking = State::Refused;
        if take {
            if self.body.try_reserve_exact(offer.size).is_err() {
                self.taking = State::Failed;
                return Err(Error::NoMemory);
            }
            self.taking = State::Moving(0, offer.pieces());
        }
        Ok(())
    }
    /// Exactly once, even if the last confirmation is lost.
    pub fn collect(&mut self) -> Option<Parcel> {
        if self.taking != State::Saving || self.body.is_empty() {
            return None;
        }
        Some(Parcel { offer: self.incoming?, body: core::mem::take(&mut self.body) })
    }
    /// Called after parsing and the drawer's commit marker. A deferred write does neither.
    pub fn saved(&mut self, success: bool, now: u32) {
        if self.end.is_none() && self.taking == State::Saving && self.body.is_empty() {
            self.taking = if success { State::Done } else { State::Failed };
            self.last = now;
            self.reply = true;
        }
    }
    fn stop(&mut self, why: End) {
        self.end = Some(why);
        self.body = Vec::new();
        self.out = None;
        for s in [&mut self.sending, &mut self.taking] {
            if matches!(s, State::Offered | State::Moving(..) | State::Saving) {
                *s = State::Stopped
            }
        }
    }
    fn header(&self, b: &mut [u8], op: u8, i: u16) {
        b[..4].copy_from_slice(MAGIC);
        b[4..8].copy_from_slice(&self.local.to_le_bytes());
        b[8..12].copy_from_slice(&self.peer.to_le_bytes());
        b[12] = op;
        b[13..HEAD].copy_from_slice(&i.to_le_bytes());
    }
    pub fn cancel(&mut self, r: &mut dyn Radio) {
        if self.end.is_none() {
            let mut b = [0; HEAD];
            self.header(&mut b, STOP, 0);
            let _ = r.send(&b);
            self.stop(End::Cancel);
        }
    }
    fn packet(&mut self, b: &[u8], now: u32) {
        if b.len() < HEAD
            || &b[..4] != MAGIC
            || b[4..8] != self.peer.to_le_bytes()
            || b[8..12] != self.local.to_le_bytes()
        {
            return;
        }
        let i = u16::from_le_bytes([b[13], b[14]]);
        let data = &b[HEAD..];
        let bare = i == 0 && data.is_empty();
        match b[12] {
            STOP if bare => self.stop(End::Peer),
            OFFER if i == 0 => {
                let Some(offer) = Offer::read(data) else { return };
                if self.incoming == Some(offer) {
                    self.reply = true
                } else if self.taking == State::Empty {
                    self.incoming = Some(offer);
                    self.taking = State::Offered;
                    self.last = now;
                }
            }
            DATA => {
                let Some(offer) = self.incoming else { return };
                let start = i as usize * PIECE;
                if start >= offer.size || data.len() != (offer.size - start).min(PIECE) {
                    return;
                }
                self.reply = true;
                if self.taking != State::Moving(i, offer.pieces()) {
                    return;
                }
                self.body.extend_from_slice(data);
                self.sum.add(data);
                self.last = now;
                self.taking = if i + 1 < offer.pieces() {
                    State::Moving(i + 1, offer.pieces())
                } else if core::mem::replace(&mut self.sum, Hash::new()).finish() == offer.sum {
                    State::Saving
                } else {
                    self.body = Vec::new();
                    State::Failed
                };
            }
            op if data.is_empty() && self.sent.is_some() => {
                let Some(p) = &self.out else { return };
                let n = p.offer.pieces();
                self.sending = match (op, self.sending) {
                    (NEXT, State::Offered) if i == 0 => State::Moving(0, n),
                    (NEXT, State::Moving(j, _)) if i == j + 1 && i < n => State::Moving(i, n),
                    (SAVED, State::Moving(j, _)) if j + 1 == n && i == n => State::Done,
                    (NO, State::Offered) if bare => State::Refused,
                    (FAIL, _) if bare => State::Failed,
                    _ => return,
                };
                if !matches!(self.sending, State::Moving(..)) {
                    self.out = None
                }
                self.last = now;
                self.sent = None;
            }
            _ => {}
        }
    }
    /// Bounded work even for a continuously readable radio. Repeated frames never buy more time.
    pub fn step(&mut self, r: &mut dyn Radio, now: u32) {
        if self.end.is_some() {
            return;
        }
        if now.wrapping_sub(self.last) >= IDLE {
            self.stop(End::Timeout)
        } else if self.pump(r, now).is_err() {
            self.stop(End::Radio)
        }
    }
    fn pump(&mut self, r: &mut dyn Radio, now: u32) -> Res<()> {
        let mut b = [0; FRAME];
        for _ in 0..4 {
            let len = r.receive(&mut b)?;
            if len == 0 {
                break;
            }
            self.packet(b.get(..len).ok_or(BAD)?, now);
            if self.end.is_some() {
                return Ok(());
            }
        }
        if core::mem::take(&mut self.reply) {
            let reply = match self.taking {
                State::Moving(i, _) => Some((NEXT, i)),
                State::Done => self.incoming.map(|o| (SAVED, o.pieces())),
                State::Refused => Some((NO, 0)),
                State::Failed => Some((FAIL, 0)),
                _ => None,
            };
            if let Some((op, i)) = reply {
                self.header(&mut b, op, i);
                r.send(&b[..HEAD])?;
            }
        }
        if self.sent.is_some_and(|t| now.wrapping_sub(t) < RETRY) {
            return Ok(());
        }
        let Some(p) = &self.out else { return Ok(()) };
        let len = match self.sending {
            State::Offered => {
                self.header(&mut b, OFFER, 0);
                b[HEAD] = p.offer.kind as u8;
                b[HEAD + 1..HEAD + 5].copy_from_slice(&(p.offer.size as u32).to_le_bytes());
                b[HEAD + 5..HEAD + 37].copy_from_slice(&p.offer.sum);
                37
            }
            State::Moving(i, _) => {
                self.header(&mut b, DATA, i);
                let left = &p.body[i as usize * PIECE..];
                let len = left.len().min(PIECE);
                b[HEAD..HEAD + len].copy_from_slice(&left[..len]);
                len
            }
            _ => return Ok(()),
        };
        self.sent = Some(now);
        r.send(&b[..HEAD + len])
    }
}
#[cfg(test)]
mod tests;
