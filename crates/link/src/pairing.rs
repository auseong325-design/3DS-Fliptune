// SPDX-License-Identifier: MIT
use super::hash::{digest, Hash};
use alloc::vec::Vec;
use core::net::Ipv4Addr;
use ft_base::{Error, Files, Res};
pub const PORT: u16 = 47731;
pub const PAIR: &str = "/_dsimusic/wifi/pairing.dat";
pub const CTR_PAIR: &str = "/3ds/Fliptune/link/pairing.dat";
pub struct Pairing(Vec<u8>);
impl Drop for Pairing {
    fn drop(&mut self) {
        self.0.fill(0);
        core::hint::black_box(&mut self.0);
    }
}
impl Pairing {
    pub fn read(card: &dyn Files) -> Res<Self> {
        // A damaged local registration must not silently select a different PC.
        match card.read(CTR_PAIR, 1604) {
            Err(Error::Missing) => Self::parse(card.read(PAIR, 1604)?),
            other => Self::parse(other?),
        }
    }
    pub fn parse(bytes: Vec<u8>) -> Res<Self> {
        let p = Self(bytes);
        let n = p.0.len();
        if !(69..=1604).contains(&n) || !p.0.starts_with(b"DMW1") || digest(&p.0[..n - 32]) != p.0[n - 32..] {
            return Err(Error::Bad("pairing"));
        }
        Ok(p)
    }
    /// A public sync origin, stable across restarts of a registered card.
    pub fn origin(&self) -> u32 {
        super::word(&self.0[self.0.len() - 32..]).max(1)
    }
    pub fn certificate(&self) -> &[u8] {
        &self.0[36..self.0.len() - 32]
    }
    pub(super) fn login(&self) -> &[u8] {
        &self.0[..36]
    }
    pub fn beacon(&self, lan: Lan, from: Ipv4Addr, p: &[u8]) -> bool {
        if p.len() != 40 || !p.starts_with(b"DMA1") || p[4..8] != from.octets() || !lan.allows(from) {
            return false;
        }
        let mac = hmac(&self.login()[4..], &p[..8]);
        let mut diff = 0;
        for (x, y) in mac.iter().zip(&p[8..]) {
            diff |= x ^ y
        }
        core::hint::black_box(diff) == 0
    }
}
fn hmac(key: &[u8], data: &[u8]) -> [u8; 32] {
    let pad = |c: u8| {
        let mut b = [c; 64];
        for (v, k) in b.iter_mut().zip(key) {
            *v ^= k
        }
        let mut h = Hash::new();
        h.add(&b);
        h
    };
    let mut inner = pad(0x36);
    inner.add(data);
    let mut outer = pad(0x5c);
    outer.add(&inner.finish());
    outer.finish()
}
#[derive(Clone, Copy, Debug)]
pub struct Lan {
    pub ip: Ipv4Addr,
    pub mask: Ipv4Addr,
}
impl Lan {
    pub fn manual(self, address: &str) -> Option<Ipv4Addr> {
        address.parse().ok().filter(|ip| self.allows(*ip))
    }
    pub fn allows(self, peer: Ipv4Addr) -> bool {
        let host = !u32::from(self.mask);
        let a = u32::from(self.ip);
        let b = u32::from(peer);
        let unicast = |v: u32| v & host != 0 && v & host != host;
        self.ip.is_private()
            && peer.is_private()
            && a != b
            && (3..=0xffffff).contains(&host)
            && host & (host + 1) == 0
            && (a ^ b) & !host == 0
            && unicast(a)
            && unicast(b)
    }
}
#[test]
fn discovery() {
    let mut card = alloc::vec![0;69];
    card[..4].copy_from_slice(b"DMW1");
    let sum = digest(&card[..37]);
    card[37..].copy_from_slice(&sum);
    let p = Pairing::parse(card).unwrap();
    let lan = Lan { ip: Ipv4Addr::new(192, 168, 0, 2), mask: Ipv4Addr::new(255, 255, 255, 0) };
    for s in ["10.0.0.1", "192.168.0.255", "192.168.0.0", "192.168.0.2", "8.8.8.8", "127.0.0.1", "invalid"] {
        assert!(lan.manual(s).is_none())
    }
    let ip = lan.manual("192.168.0.9").unwrap();
    let mut b = [0; 40];
    b[..4].copy_from_slice(b"DMA1");
    b[4..8].copy_from_slice(&ip.octets());
    let mac = hmac(&[0; 32], &b[..8]);
    b[8..].copy_from_slice(&mac);
    assert!(p.beacon(lan, ip, &b));
    for i in 0..40 {
        b[i] ^= 1;
        assert!(!p.beacon(lan, ip, &b));
        b[i] ^= 1
    }
    assert_eq!(
        hmac(&[0x0b; 20], b"Hi There"),
        [
            0xb0, 0x34, 0x4c, 0x61, 0xd8, 0xdb, 0x38, 0x53, 0x5c, 0xa8, 0xaf, 0xce, 0xaf, 0x0b, 0xf1, 0x2b, 0x88, 0x1d,
            0xc2, 0x00, 0xc9, 0x83, 0x3d, 0xa7, 0x26, 0xe9, 0x37, 0x6c, 0x2e, 0x32, 0xcf, 0xf7
        ]
    );
}
