// SPDX-License-Identifier: MIT
//! Short-lived PC invitations. Only the saved registration is used by the ordinary file link.
use super::{hash::digest, End, Lan, Pairing, Step, Wire};
use alloc::{string::String, vec::Vec};
use core::net::Ipv4Addr;
use ft_base::{Error, Res};

pub const INVITE_FAMILY: &str = "FT3:";
pub const INVITE_PREFIX: &str = "FT3:1:";

pub enum SetupRequest {
    Search,
    Qr(Invitation),
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SetupPhase {
    #[default]
    Searching,
    Contacting,
    Compare(u32),
    Approval(u32),
    Saving,
}
/// The only part of enrollment that may be copied into drawing or diagnostic code.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupView {
    pub phase: SetupPhase,
    pub peers: Vec<Ipv4Addr>,
    /// Display hints only. Never choose a peer or authorize a session by name.
    pub names: Vec<(Ipv4Addr, String)>,
    pub qr: bool,
}
impl SetupView {
    pub fn nickname(&self, ip: Ipv4Addr) -> Option<&str> {
        self.names.iter().find(|(addr, _)| *addr == ip).map(|(_, name)| name.as_str())
    }
    fn set_name(&mut self, ip: Ipv4Addr, name: Option<&str>) -> Result<(), End> {
        if self.nickname(ip) != name {
            self.names.retain(|(addr, _)| *addr != ip);
            if let Some(s) = name {
                let mut copy = String::new();
                copy.try_reserve_exact(s.len()).map_err(|_| End::Memory)?;
                copy.push_str(s);
                self.names.push((ip, copy));
            }
        }
        Ok(())
    }
}

/// Shared by first registration and authenticated legacy Hello messages.
pub fn nickname_char(c: char) -> bool {
    !c.is_control()
        && !matches!(c, '\u{061c}' | '\u{200b}' | '\u{200e}'..='\u{200f}' |
        '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}
pub fn nickname(value: &str) -> Option<&str> {
    if !value.chars().all(nickname_char) {
        return None;
    }
    let name = value.trim();
    (name.len() <= MAX_NAME
        && name.chars().count() <= 16
        && name.chars().any(|c| !c.is_whitespace() && !matches!(c, '\u{200c}' | '\u{200d}')))
    .then_some(name)
}

pub struct Invitation {
    ip: Ipv4Addr,
    fingerprint: [u8; 32],
    ticket: [u8; 16],
}
impl Drop for Invitation {
    fn drop(&mut self) {
        self.ticket.fill(0);
        core::hint::black_box(&mut self.ticket);
    }
}
impl Invitation {
    pub fn parse(data: &[u8]) -> Res<Self> {
        const BAD: Error = Error::Bad("PC invitation");
        fn unhex<const N: usize>(src: &[u8], dst: &mut [u8; N]) -> Res<()> {
            let digit = |c: u8| match c {
                b'0'..=b'9' => Ok(c - b'0'),
                b'A'..=b'F' => Ok(c - b'A' + 10),
                _ => Err(BAD),
            };
            if src.len() != 2 * N {
                return Err(BAD);
            }
            for (v, hex) in dst.iter_mut().zip(src.as_chunks::<2>().0) {
                *v = digit(hex[0])? * 16 + digit(hex[1])?;
            }
            Ok(())
        }
        if data.len() > 119 {
            return Err(BAD);
        }
        let mut fields = data.strip_prefix(INVITE_PREFIX.as_bytes()).ok_or(BAD)?.split(|c| *c == b':');
        let ip: Ipv4Addr =
            core::str::from_utf8(fields.next().ok_or(BAD)?).map_err(|_| BAD)?.parse().map_err(|_| BAD)?;
        if !ip.is_private() {
            return Err(BAD);
        }
        let mut qr = Self { ip, fingerprint: [0; 32], ticket: [0; 16] };
        unhex(fields.next().ok_or(BAD)?, &mut qr.fingerprint)?;
        unhex(fields.next().ok_or(BAD)?, &mut qr.ticket)?;
        if fields.next().is_some() || qr.ticket == [0; 16] || qr.fingerprint == [0; 32] {
            return Err(BAD);
        }
        Ok(qr)
    }
    pub fn ip(&self) -> Ipv4Addr {
        self.ip
    }
}

// The existing op 23 Hello accepts at most 34 bytes including its two header bytes.
const MAX_NAME: usize = 32;
const MAX_DER: usize = 1536;
pub const MAX_OFFER: usize = 8 + 1 + MAX_NAME + MAX_DER;
const PEERS: usize = 6;
const FRESH_MS: u64 = 6_000;

pub struct Offer {
    pub ip: Ipv4Addr,
    der: Vec<u8>,
    until: u64,
}
impl Offer {
    pub fn certificate(&self) -> &[u8] {
        &self.der
    }
}

/// Listen only for explicit desktop invitations. No scan of other addresses.
pub struct Invitations {
    lan: Lan,
    pub view: SetupView,
    qr: Option<Invitation>,
    offers: Vec<Offer>,
}
impl Invitations {
    pub fn new(lan: Lan, request: SetupRequest) -> Result<Self, End> {
        let qr = match request {
            SetupRequest::Search => None,
            SetupRequest::Qr(qr) if lan.allows(qr.ip) => Some(qr),
            SetupRequest::Qr(_) => return Err(End::Network),
        };
        let mut view = SetupView { qr: qr.is_some(), ..Default::default() };
        view.peers.try_reserve_exact(PEERS).map_err(|_| End::Memory)?;
        view.names.try_reserve_exact(PEERS).map_err(|_| End::Memory)?;
        let mut offers = Vec::new();
        offers.try_reserve_exact(PEERS).map_err(|_| End::Memory)?;
        Ok(Self { lan, view, qr, offers })
    }
    pub fn directed(&self) -> Option<Ipv4Addr> {
        self.qr.as_ref().map(Invitation::ip)
    }
    pub fn expire(&mut self, now: u64) {
        if self.view.phase != SetupPhase::Searching {
            return;
        }
        self.offers.retain(|o| now < o.until);
        self.view.peers.retain(|ip| self.offers.iter().any(|o| o.ip == *ip));
        self.view.names.retain(|(ip, _)| self.offers.iter().any(|o| o.ip == *ip));
    }
    /// An advertisement is an address candidate, never authorization to exchange files.
    pub fn see(&mut self, from: Ipv4Addr, packet: &[u8], now: u64) -> Result<(), End> {
        self.expire(now);
        if self.view.phase != SetupPhase::Searching
            || !self.lan.allows(from)
            || !(9..=MAX_OFFER).contains(&packet.len())
            || packet[4..8] != from.octets()
        {
            return Ok(());
        }
        let (name, der) = match &packet[..4] {
            b"DMP1" => (None, &packet[8..]),
            b"DMP2" => {
                let n = usize::from(packet[8]);
                if !(1..=MAX_NAME).contains(&n) || packet.len() <= 9 + n {
                    return Ok(());
                }
                let Ok(raw) = core::str::from_utf8(&packet[9..9 + n]) else { return Ok(()) };
                let Some(name) = nickname(raw) else { return Ok(()) };
                (Some(name), &packet[9 + n..])
            }
            _ => return Ok(()),
        };
        if der.len() > MAX_DER {
            return Ok(());
        }
        if self.qr.as_ref().is_some_and(|qr| qr.ip != from || digest(der) != qr.fingerprint) {
            return Ok(());
        }
        let until = now.saturating_add(FRESH_MS);
        if let Some(o) = self.offers.iter_mut().find(|o| o.ip == from) {
            // Don't change the certificate behind an address already on screen.
            if o.der == der {
                self.view.set_name(from, name)?;
                o.until = until;
            }
        } else if self.offers.len() < PEERS {
            let mut copy = Vec::new();
            copy.try_reserve_exact(der.len()).map_err(|_| End::Memory)?;
            copy.extend_from_slice(der);
            self.view.set_name(from, name)?;
            self.offers.push(Offer { ip: from, der: copy, until });
            self.view.peers.push(from);
        }
        Ok(())
    }
    pub fn choose(&mut self, selected: Option<Ipv4Addr>, now: u64) -> Option<Offer> {
        self.expire(now);
        if self.view.phase != SetupPhase::Searching {
            return None;
        }
        let ip = self.directed().or(selected)?;
        let index = self.offers.iter().position(|o| o.ip == ip)?;
        let chosen = self.offers.swap_remove(index);
        self.offers.clear();
        self.view.peers.clear();
        self.view.names.retain(|(addr, _)| *addr == ip);
        self.view.phase = SetupPhase::Contacting;
        Some(chosen)
    }
    pub fn start<W: Wire>(&mut self, wire: W, pc: Offer, nonce: [u8; 16], now: u64) -> Result<Enrollment<W>, End> {
        if self.view.phase != SetupPhase::Contacting || !self.lan.allows(pc.ip) || nonce == [0; 16] {
            return Err(End::Protocol);
        }
        let mut request = [0; 36];
        request[..4].copy_from_slice(b"DMP1");
        if let Some(qr) = self.qr.take() {
            if qr.ip != pc.ip || digest(pc.certificate()) != qr.fingerprint {
                return Err(End::Auth);
            }
            request[4..20].copy_from_slice(&qr.ticket);
        } else if self.view.qr {
            return Err(End::Auth);
        }
        request[20..].copy_from_slice(&nonce);
        Ok(Enrollment {
            wire,
            pc,
            request,
            response: [0; 36],
            at: 0,
            state: Turn::Tls,
            qr: self.view.qr,
            deadline: now.saturating_add(18_000),
            code: 0,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    Tls,
    Hello,
    Challenge,
    WaitForUser,
    Match,
    Token,
    Complete,
}

/// One step per worker turn. The transport has the same certificate check,
/// TLS settings and nonblocking semantics as a registered session.
pub struct Enrollment<W: Wire> {
    wire: W,
    pc: Offer,
    request: [u8; 36],
    response: [u8; 36],
    at: usize,
    state: Turn,
    qr: bool,
    deadline: u64,
    code: u32,
}
impl<W: Wire> Drop for Enrollment<W> {
    fn drop(&mut self) {
        self.request.fill(0);
        self.response.fill(0);
        core::hint::black_box((&mut self.request, &mut self.response));
    }
}
impl<W: Wire> Enrollment<W> {
    pub fn phase(&self) -> SetupPhase {
        match self.state {
            Turn::WaitForUser => SetupPhase::Compare(self.code),
            Turn::Match | Turn::Token => SetupPhase::Approval(self.code),
            Turn::Complete => SetupPhase::Saving,
            _ => SetupPhase::Contacting,
        }
    }
    pub fn confirm(&mut self, code: u32) -> bool {
        if self.state == Turn::WaitForUser && self.code == code {
            self.state = Turn::Match;
            return true;
        }
        false
    }
    fn challenge(&mut self) -> Result<(), End> {
        if &self.response[..4] != b"DMC1" || self.response[4..20] == [0; 16] {
            return Err(End::Auth);
        }
        let mut hash = super::hash::Hash::new();
        hash.add(b"DMP1");
        hash.add(&digest(self.pc.certificate()));
        hash.add(&self.request[20..]);
        hash.add(&self.response[4..20]);
        let [a, b, c, d, ..] = hash.finish();
        self.code = u32::from_be_bytes([a, b, c, d]) % 1_000_000;
        self.request.fill(0);
        self.response.fill(0);
        Ok(())
    }
    pub fn step(&mut self, now: u64) -> Result<Step, End> {
        if now >= self.deadline {
            return Err(End::Timeout);
        }
        let wait = Step::Wait(8);
        let (n, size) = match self.state {
            Turn::Tls => {
                if !self.wire.handshake().map_err(|_| End::Tls)? {
                    return Ok(wait);
                }
                self.state = Turn::Hello;
                return Ok(Step::Did);
            }
            Turn::Hello => (self.wire.send(&self.request[self.at..]).map_err(|_| End::Network)?, 36),
            Turn::Challenge => (self.wire.recv(&mut self.response[self.at..20]).map_err(|_| End::Auth)?, 20),
            Turn::WaitForUser => return Ok(Step::Wait(25)),
            Turn::Match => (self.wire.send(&b"DMY1"[self.at..]).map_err(|_| End::Network)?, 4),
            Turn::Token => (self.wire.recv(&mut self.response[self.at..]).map_err(|_| End::Auth)?, 36),
            Turn::Complete => return Ok(Step::Wait(100)),
        };
        if n > size - self.at {
            return Err(End::Protocol);
        }
        if n == 0 {
            return Ok(wait);
        }
        self.at += n;
        if self.at == size {
            self.at = 0;
            self.state = match self.state {
                Turn::Hello => Turn::Challenge,
                Turn::Challenge => {
                    self.challenge()?;
                    self.deadline = now.saturating_add(48_000);
                    if self.qr {
                        Turn::Token
                    } else {
                        Turn::WaitForUser
                    }
                }
                Turn::Match => Turn::Token,
                Turn::Token if &self.response[..4] == b"DMW1" && self.response[4..] != [0; 32] => Turn::Complete,
                _ => return Err(End::Auth),
            }
        }
        Ok(Step::Did)
    }
    pub fn finish(self) -> Result<Pairing, End> {
        if self.state != Turn::Complete {
            return Err(End::Auth);
        }
        let mut data = Vec::new();
        data.try_reserve_exact(68 + self.pc.der.len()).map_err(|_| End::Memory)?;
        data.extend_from_slice(&self.response);
        data.extend_from_slice(self.pc.certificate());
        data.extend_from_slice(&digest(&data));
        Pairing::parse(data).map_err(|_| End::Auth)
    }
}

#[cfg(test)]
mod tests;
