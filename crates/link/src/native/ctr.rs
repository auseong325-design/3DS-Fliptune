// SPDX-License-Identifier: MIT
use super::*;
use crate::{End, Files, Ipv4Addr, Lan, Link, Phase, Player, Step, View};
use core::sync::atomic::{AtomicBool, Ordering};

unsafe extern "C" {
    fn ft_net_open(ip: *mut u8, mask: *mut u8) -> i32;
    fn ft_net_beacon(packet: *mut u8, from: *mut u8) -> i32;
    fn ft_net_alive() -> i32;
    fn ft_net_connect(ip: *const u8) -> i32;
    fn ft_net_poll() -> i32;
    fn ft_net_random(p: *mut u8, n: usize) -> i32;
    fn ft_net_close();
}
static TAKEN: AtomicBool = AtomicBool::new(false);
/// One worker owns this page. Hooks only signal that it must close.
pub struct Page<'a> {
    lan: Lan,
    pub manual_only: bool,
    pair: Pairing,
    card: &'a dyn Files,
    player: Option<&'a mut dyn Player>,
    view: View,
    session: Option<Link<'a, Tls>>,
    check: u64,
    deadline: u64,
}
impl<'a> Page<'a> {
    pub fn open(pair: Pairing, card: &'a dyn Files, player: &'a mut dyn Player) -> Res<Self> {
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
        let lan = Lan { ip: ip.into(), mask: mask.into() };
        Ok(Self {
            lan,
            manual_only: rc != 0,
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
        // The TLS owner is gone. The guard prevents another simultaneous page.
        unsafe { ft_net_close() }
        TAKEN.store(false, Ordering::Release)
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
