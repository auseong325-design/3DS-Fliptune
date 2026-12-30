// SPDX-License-Identifier: MIT
//! Device side of Fliptune's v1 PC link. One request in flight, one owner.
#![no_std]
extern crate alloc;
mod files;
pub mod handoff;
mod hash;
mod invite;
#[cfg(feature = "native")]
pub mod native;
mod pairing;
mod path;
mod player;
mod song;
use alloc::{string::String, vec::Vec};
use core::net::Ipv4Addr;
use files::{Transfer, Turn};
pub use ft_base::Step;
use ft_base::{Error, Files, Res};
pub use invite::*;
pub use pairing::*;
pub use path::{allowed, Access};
pub use player::*;

pub const CHUNK: usize = 31 * 512;
pub const ROOT: &str = "/3ds/Fliptune";
/// Create these once, one per safe worker turn, before starting discovery.
pub const FOLDERS: [&str; 4] = ["/3ds", ROOT, files::PARTS, files::BIN];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Status {
    OkStatus,
    Again,
    Invalid,
    Rejected,
    Disk,
    Exists,
    Mismatch,
    Stop,
    Space,
    Empty,
    /// Internal, never on the wire.
    Busy,
}
pub type Reply<T> = core::result::Result<T, Status>;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Discovery,
    Connecting,
    Handshake,
    SignIn,
    Connected,
    Listing,
    Sending,
    Receiving,
    Matching,
    Ended,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Closed,
    Lid,
    Network,
    Tls,
    Auth,
    Protocol,
    Timeout,
    Memory,
    Unpaired,
}
#[derive(Debug)]
pub struct View {
    pub phase: Phase,
    pub local: Ipv4Addr,
    pub peer: Ipv4Addr,
    pub file: String,
    pub done: u32,
    pub total: u32,
    pub bytes_per_second: u32,
    pub last: Option<(u8, Status)>,
    /// Unchanged by the periodic Info and Song requests.
    pub last_transfer: Option<Status>,
    pub end: Option<End>,
    rate_from: u64,
    base: u32,
}
impl View {
    pub fn new(local: Ipv4Addr) -> Self {
        Self {
            phase: Phase::Discovery,
            local,
            peer: Ipv4Addr::UNSPECIFIED,
            file: String::new(),
            done: 0,
            total: 0,
            bytes_per_second: 0,
            last: None,
            last_transfer: None,
            end: None,
            rate_from: 0,
            base: 0,
        }
    }
    fn start(&mut self, s: &str, now: u64) -> Reply<()> {
        self.file.clear();
        self.file.try_reserve(s.len()).map_err(|_| Status::Space)?;
        self.file.push_str(s);
        self.done = 0;
        self.total = 0;
        self.base = 0;
        self.rate_from = now;
        self.bytes_per_second = 0;
        Ok(())
    }
    fn progress(&mut self, n: usize, now: u64) {
        self.done += n as u32;
        self.bytes_per_second = (u64::from(self.done - self.base) * 1000 / now.saturating_sub(self.rate_from).max(1))
            .min(u32::MAX as u64) as u32;
    }
}
/// Only authenticated TLS. Zero bytes means pending, EOF is an error.
pub trait Wire {
    fn handshake(&mut self) -> Res<bool> {
        Ok(true)
    }
    fn send(&mut self, data: &[u8]) -> Res<usize>;
    fn recv(&mut self, data: &mut [u8]) -> Res<usize>;
}
#[derive(PartialEq, Clone, Copy)]
enum State {
    Handshake,
    Login,
    Welcome,
    Header,
    Body,
    Run,
    Send,
    End,
}
pub struct Link<'a, W: Wire> {
    wire: W,
    card: &'a dyn Files,
    player: &'a mut dyn Player,
    view: View,
    state: State,
    deadline: u64,
    watch_idle: bool,
    at: usize,
    need: usize,
    input: Vec<u8>,
    output: Vec<u8>,
    transfer: Transfer,
    air: song::Air,
    cancel: bool,
}
fn word(p: &[u8]) -> u32 {
    u32::from_le_bytes([p[0], p[1], p[2], p[3]])
}
fn buffer() -> Res<Vec<u8>> {
    let mut v = Vec::new();
    v.try_reserve_exact(CHUNK + 4).map_err(|_| Error::NoMemory)?;
    v.resize(CHUNK + 4, 0);
    Ok(v)
}
impl<'a, W: Wire> Link<'a, W> {
    pub fn new(
        wire: W,
        card: &'a dyn Files,
        player: &'a mut dyn Player,
        pair: &Pairing,
        local: Ipv4Addr,
        peer: Ipv4Addr,
        now: u64,
    ) -> Res<Self> {
        let mut view = View::new(local);
        view.phase = Phase::Handshake;
        view.peer = peer;
        let input = buffer()?;
        let mut output = buffer()?;
        output[..36].copy_from_slice(pair.login());
        Ok(Self {
            wire,
            card,
            player,
            view,
            state: State::Handshake,
            deadline: now.saturating_add(18000),
            watch_idle: false,
            at: 0,
            need: 36,
            input,
            output,
            transfer: Transfer::default(),
            air: song::Air::default(),
            cancel: false,
        })
    }
    pub fn view(&self) -> &View {
        &self.view
    }
    pub fn cancel(&mut self) {
        self.cancel = self.transfer.active()
    }
    pub fn close(&mut self, reason: End) {
        if self.state == State::End {
            return;
        }
        self.view.phase = Phase::Ended;
        self.view.end = Some(reason);
        self.state = State::End;
        self.air.close(self.player);
        self.transfer = Transfer::default();
        self.output.fill(0);
        core::hint::black_box(&mut self.output);
    }
    pub fn step(&mut self, now_ms: u64) -> Step {
        match self.poll(now_ms) {
            Ok(step) => step,
            Err(e) => {
                self.close(e);
                Step::Did
            }
        }
    }
    fn poll(&mut self, now: u64) -> core::result::Result<Step, End> {
        use State::*;
        if self.state == End {
            return Ok(Step::Wait(1000));
        }
        if now >= self.deadline {
            return Err(crate::End::Timeout);
        }
        self.air.expire(self.player, now);
        match self.state {
            Handshake => {
                if !self.wire.handshake().map_err(|_| crate::End::Tls)? {
                    return Ok(Step::Wait(1));
                }
                self.state = Login;
                self.view.phase = Phase::SignIn;
            }
            Login | Send => {
                let n = self.wire.send(&self.output[self.at..self.need]).map_err(|_| crate::End::Network)?;
                if n > self.need - self.at {
                    return Err(crate::End::Protocol);
                }
                if n == 0 {
                    return Ok(Step::Wait(1));
                }
                self.at += n;
                if self.at == self.need {
                    self.at = 0;
                    self.need = 4;
                    if self.state == Login {
                        self.output[..36].fill(0);
                        self.state = Welcome;
                    } else {
                        self.state = Header;
                        self.deadline = if self.watch_idle { now.saturating_add(45000) } else { u64::MAX };
                    }
                }
            }
            Welcome | Header | Body => {
                let n = self.wire.recv(&mut self.input[self.at..self.need]).map_err(|_| {
                    if self.state == Welcome {
                        crate::End::Auth
                    } else {
                        crate::End::Network
                    }
                })?;
                if n > self.need - self.at {
                    return Err(crate::End::Protocol);
                }
                if n == 0 {
                    return Ok(Step::Wait(3));
                }
                if self.state == Header && self.at == 0 {
                    self.deadline = now.saturating_add(25000)
                }
                self.at += n;
                if self.at == self.need {
                    if self.state == Welcome {
                        if &self.input[..4] != b"LINK" {
                            return Err(crate::End::Auth);
                        }
                        self.at = 0;
                        self.state = Header;
                        self.view.phase = Phase::Connected;
                        self.deadline = u64::MAX;
                    } else {
                        let n = u16::from_le_bytes([self.input[2], self.input[3]]) as usize;
                        if n > CHUNK || self.input[1] != 0 {
                            return Err(crate::End::Protocol);
                        }
                        self.need = 4 + n;
                        self.state = if self.at == self.need { Run } else { Body };
                    }
                }
            }
            Run => {
                let op = self.input[0];
                let transferring = matches!(self.view.phase, Phase::Sending | Phase::Receiving | Phase::Matching)
                    || matches!(op, 5 | 8 | 17..=19);
                let (status, n) = match self.dispatch(now) {
                    Ok(None) => return Ok(Step::Did),
                    Ok(Some(v)) => v,
                    Err(Status::Busy) if self.deadline.saturating_sub(now) > 5500 => return Ok(Step::Wait(10)),
                    Err(e) => {
                        self.air.abort();
                        self.transfer = Transfer::default();
                        self.cancel = false;
                        (
                            if e == Status::Busy || e == Status::Again || e == Status::OkStatus {
                                Status::Stop
                            } else {
                                e
                            },
                            0,
                        )
                    }
                };
                self.view.last = Some((op, status));
                if !self.transfer.active() {
                    if transferring {
                        self.view.last_transfer = Some(if op == 11 { Status::Stop } else { status });
                    }
                    self.view.phase = Phase::Connected
                }
                self.output[..4].copy_from_slice(&[op, status as u8, n as u8, (n >> 8) as u8]);
                self.need = 4 + n;
                self.at = 0;
                self.state = Send;
            }
            End => {}
        }
        Ok(Step::Did)
    }
    fn dispatch(&mut self, now: u64) -> files::Result {
        let op = self.input[0];
        let p = &self.input[4..self.need];
        let out = &mut self.output[4..];
        if matches!(op, 1 | 4 | 7 | 14 | 20) {
            self.player.refresh();
        }
        if op == 11 && p.is_empty() {
            self.transfer = Transfer::default();
            self.cancel = false;
            return Ok(Some((Status::OkStatus, 0)));
        }
        if self.cancel {
            return Err(Status::Stop);
        }
        if self.transfer.active() || matches!(op,2|3|5..=10|12|13|16..=19) {
            self.view.phase = match op {
                2 | 16 => Phase::Listing,
                5 => Phase::Receiving,
                8 => Phase::Sending,
                17..=19 => Phase::Matching,
                _ => self.view.phase,
            };
            return self.transfer.one(&mut Turn {
                op,
                p,
                out,
                now,
                view: &mut self.view,
                player: self.player,
                card: self.card,
            });
        }
        let n = match op {
            15 if p == [1] || p == [1, 1] => {
                // 1.1 keeps polling even on an unselected console. 1.0 never opts in.
                self.watch_idle |= p.len() == 2;
                let meta = self.player.info();
                let free = (self.card.free().unwrap_or(0) >> 10).min(u32::MAX as u64) as u32;
                out[..4].copy_from_slice(&[1, meta.counts as u8, b'3', 1 + self.player.is_new() as u8]);
                out[4..8].copy_from_slice(&meta.id.to_le_bytes());
                out[8..12].copy_from_slice(&meta.minutes.to_le_bytes());
                out[12..16].copy_from_slice(&free.to_le_bytes());
                16
            }
            23 => match self.air.turn(self.player, now, p, out)? {
                Some(n) => n,
                None => return Ok(None),
            },
            20..=22 | 24 if !p.is_empty() && !self.player.safe_to_write() => return Err(Status::Busy),
            _ => player::message(self.player, op, p, out)?,
        };
        Ok(Some((Status::OkStatus, n)))
    }
}
impl<W: Wire> Drop for Link<'_, W> {
    fn drop(&mut self) {
        self.close(End::Closed)
    }
}
#[cfg(all(test, ft_schannel, feature = "native", target_os = "linux"))]
mod desktop;
#[cfg(all(test, ft_schannel, feature = "native", target_os = "linux"))]
#[path = "../../../tools/link-test/host.rs"]
mod host;
#[cfg(test)]
mod tests;
