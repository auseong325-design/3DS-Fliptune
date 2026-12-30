// SPDX-License-Identifier: MIT
use super::*;
use crate::{
    End, Enrollment, Files, Invitations, Ipv4Addr, Lan, Link, Offer, Phase, Player, SetupRequest, SetupView, Step,
    View, MAX_OFFER,
};
use core::sync::atomic::{AtomicBool, Ordering};

unsafe extern "C" {
    fn ft_net_open(ip: *mut u8, mask: *mut u8) -> i32;
    fn ft_net_beacon(packet: *mut u8, from: *mut u8) -> i32;
    fn ft_net_offer(packet: *mut u8, capacity: usize, from: *mut u8) -> i32;
    fn ft_net_ask(ip: *const u8) -> i32;
    fn ft_net_alive() -> i32;
    fn ft_net_connect(ip: *const u8) -> i32;
    fn ft_net_poll() -> i32;
    fn ft_net_random(p: *mut u8, n: usize) -> i32;
    fn ft_net_close();
}
static TAKEN: AtomicBool = AtomicBool::new(false);
/// Owns the sole SOC service and sockets. Always drop TLS before releasing this guard.
struct Network {
    lan: Lan,
    manual_only: bool,
}
impl Network {
    fn open() -> Res<Self> {
        if TAKEN.swap(true, Ordering::AcqRel) {
            return Err(Error::Bad("network in use"));
        }
        let mut ip = [0; 4];
        let mut mask = [0; 4];
        // Unique SOC owner. Both address buffers have four bytes.
        let rc = unsafe { ft_net_open(ip.as_mut_ptr(), mask.as_mut_ptr()) };
        if rc < 0 {
            TAKEN.store(false, Ordering::Release);
            return Err(if rc == -2 { Error::NoMemory } else { Error::Io(rc) });
        }
        Ok(Self { lan: Lan { ip: ip.into(), mask: mask.into() }, manual_only: rc != 0 })
    }
}
impl Drop for Network {
    fn drop(&mut self) {
        // This is the unique owner of the sockets.
        unsafe { ft_net_close() }
        TAKEN.store(false, Ordering::Release)
    }
}

pub struct SetupPage {
    session: Option<Enrollment<Tls>>,
    net: Network,
    invitations: Invitations,
    offer: Option<Offer>,
    peer: Ipv4Addr,
    check: u64,
    query: u64,
    deadline: u64,
}
impl SetupPage {
    pub fn open(request: SetupRequest, now: u64) -> Result<Self, End> {
        let net = Network::open().map_err(|e| match e {
            Error::NoMemory => End::Memory,
            _ => End::Network,
        })?;
        let invitations = Invitations::new(net.lan, request)?;
        let directed = invitations.directed();
        if net.manual_only && directed.is_none() {
            return Err(End::Network);
        }
        Ok(Self {
            session: None,
            net,
            invitations,
            offer: None,
            peer: directed.unwrap_or(Ipv4Addr::UNSPECIFIED),
            check: now.saturating_add(1_000),
            query: now,
            deadline: now.saturating_add(if directed.is_some() { 20_000 } else { 120_000 }),
        })
    }
    pub fn local(&self) -> Ipv4Addr {
        self.net.lan.ip
    }
    pub fn peer(&self) -> Ipv4Addr {
        self.peer
    }
    pub fn view(&self) -> &SetupView {
        &self.invitations.view
    }
    pub fn step(&mut self, now: u64, selected: Option<Ipv4Addr>, confirm: Option<u32>) -> Result<Step, End> {
        if now >= self.check {
            self.check = now.saturating_add(1_000);
            // We still own SOC and cannot continue after a network change.
            if unsafe { ft_net_alive() } == 0 {
                return Err(End::Network);
            }
        }
        if let Some(s) = &mut self.session {
            if let Some(code) = confirm {
                s.confirm(code);
            }
            let step = s.step(now)?;
            self.invitations.view.phase = s.phase();
            return Ok(step);
        }
        if now >= self.deadline {
            return Err(End::Timeout);
        }
        if self.offer.is_none() {
            if let Some(ip) = self.invitations.directed() {
                if now >= self.query {
                    self.query = now.saturating_add(1_000);
                    // Only this QR's validated private address, borrowed for the call.
                    if unsafe { ft_net_ask(ip.octets().as_ptr()) } < 0 {
                        return Err(End::Network);
                    }
                }
            }
            let mut packet = [0; MAX_OFFER + 1];
            let mut from = [0; 4];
            // C returns a checked length and fills the four address bytes.
            let count = unsafe { ft_net_offer(packet.as_mut_ptr(), packet.len(), from.as_mut_ptr()) };
            let bytes = packet.get(..count as usize).ok_or(End::Network)?;
            if !bytes.is_empty() {
                self.invitations.see(from.into(), bytes, now)?;
            }
            let Some(pc) = self.invitations.choose(selected, now) else {
                return Ok(Step::Wait(20));
            };
            self.peer = pc.ip;
            self.offer = Some(pc);
            self.deadline = now.saturating_add(10_000);
            // Address is copied synchronously from the validated offer.
            if unsafe { ft_net_connect(self.peer.octets().as_ptr()) } < 0 {
                return Err(End::Network);
            }
            return Ok(Step::Did);
        }
        // The pending connect belongs to this page.
        let rc = unsafe { ft_net_poll() };
        if rc == 0 {
            return Ok(Step::Wait(5));
        }
        if rc < 0 {
            return Err(End::Network);
        }
        let pc = self.offer.take().ok_or(End::Protocol)?;
        let mut nonce = [0; 16];
        // SSLC fills exactly the requested nonce. There is no predictable fallback.
        if unsafe { ft_net_random(nonce.as_mut_ptr(), nonce.len()) } != 0 {
            return Err(End::Tls);
        }
        // The session field is dropped before net. TLS copies the DER.
        let tls = unsafe { Tls::pinned(rc - 1, pc.certificate(), ft_net_random) }.map_err(|_| End::Tls)?;
        self.session = Some(self.invitations.start(tls, pc, nonce, now)?);
        Ok(Step::Did)
    }
    pub fn finish(mut self) -> Result<Pairing, End> {
        self.session.take().ok_or(End::Auth)?.finish()
    }
}

/// One worker owns this page. Hooks only signal that it must close.
pub struct Page<'a> {
    lan: Lan,
    pub manual_only: bool,
    pair: Pairing,
    card: &'a dyn Files,
    player: Option<&'a mut dyn Player>,
    view: View,
    session: Option<Link<'a, Tls>>,
    net: Option<Network>,
    check: u64,
    deadline: u64,
}
impl<'a> Page<'a> {
    pub fn open(pair: Pairing, card: &'a dyn Files, player: &'a mut dyn Player) -> Res<Self> {
        let net = Network::open()?;
        let lan = net.lan;
        Ok(Self {
            lan,
            manual_only: net.manual_only,
            net: Some(net),
            pair,
            card,
            player: Some(player),
            view: View::new(lan.ip),
            session: None,
            check: 0,
            deadline: 0,
        })
    }
    pub fn lan(&self) -> Lan {
        self.lan
    }
    pub fn view(&self) -> &View {
        self.session.as_ref().map_or(&self.view, Link::view)
    }
    pub fn manual(&mut self, address: &str, now: u64) -> bool {
        if self.view().phase != Phase::Discovery {
            return false;
        }
        let Some(ip) = self.lan.manual(address) else { return false };
        self.connect(ip, now);
        true
    }
    fn connect(&mut self, peer: Ipv4Addr, now: u64) {
        self.view.peer = peer;
        self.view.phase = Phase::Connecting;
        self.deadline = now.saturating_add(10000);
        // Address is copied synchronously from the validated four bytes.
        if unsafe { ft_net_connect(peer.octets().as_ptr()) } < 0 {
            self.close(End::Network)
        }
    }
    pub fn cancel(&mut self) {
        if let Some(l) = &mut self.session {
            l.cancel()
        }
    }
    pub fn close(&mut self, end: End) {
        if self.view.end.is_some() {
            return;
        }
        if let Some(mut l) = self.session.take() {
            l.close(end);
            core::mem::swap(&mut l.view, &mut self.view);
        } else {
            self.view.phase = Phase::Ended;
            self.view.end = Some(end)
        }
        self.net.take();
    }
    pub fn step(&mut self, now: u64, lid_closed: bool) -> Step {
        if self.view.end.is_some() {
            return Step::Wait(1000);
        }
        if lid_closed {
            self.close(End::Lid);
            return Step::Did;
        }
        if now >= self.check {
            self.check = now.saturating_add(1000);
            // This page still owns SOC.
            if unsafe { ft_net_alive() } == 0 {
                self.close(End::Network)
            }
            return Step::Did;
        }
        if let Some(l) = &mut self.session {
            let step = l.step(now);
            if let Some(e) = l.view.end {
                self.close(e)
            }
            return step;
        }
        if self.view.phase == Phase::Discovery {
            let mut b = [0; 40];
            let mut from = [0; 4];
            // C checks packet length before copying into these fixed buffers.
            let rc = unsafe { ft_net_beacon(b.as_mut_ptr(), from.as_mut_ptr()) };
            let peer = from.into();
            if rc < 0 {
                self.close(End::Network)
            } else if rc == 1 && self.pair.beacon(self.lan, peer, &b) {
                self.connect(peer, now)
            }
            return Step::Wait(20);
        }
        if now >= self.deadline {
            self.close(End::Timeout);
            return Step::Did;
        }
        // Only reached with a pending connect on the page-owned socket.
        let rc = unsafe { ft_net_poll() };
        if rc == 0 {
            return Step::Wait(5);
        }
        if rc < 0 {
            self.close(End::Network);
            return Step::Did;
        }
        // Page owns the fd until TLS has been dropped. SSLC RNG failure closes the link.
        let tls = unsafe { Tls::open(rc - 1, &self.pair, ft_net_random) };
        if let (Ok(w), Some(player)) = (tls, self.player.take()) {
            match Link::new(w, self.card, player, &self.pair, self.lan.ip, self.view.peer, now) {
                Ok(l) => self.session = Some(l),
                Err(_) => self.close(End::Memory),
            }
        } else {
            self.close(End::Tls)
        }
        Step::Did
    }
}
impl Drop for Page<'_> {
    fn drop(&mut self) {
        self.close(End::Closed)
    }
}
