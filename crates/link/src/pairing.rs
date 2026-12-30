// SPDX-License-Identifier: MIT
use super::hash::{digest, Hash};
use alloc::vec::Vec;
use core::net::Ipv4Addr;
use ft_base::{Error, Files, Res};
pub const PORT: u16 = 47731;
pub const CTR_PAIR: &str = "/3ds/Fliptune/link/pairing.dat";
const NEW_PAIR: &str = "/3ds/Fliptune/link/first.tmp";
pub struct Pairing(Vec<u8>);
/// Write once into a reserved work file, read it back, and only then
/// publish the verified registration. A previous SD pairing always wins.
pub struct FirstPair {
    pair: Pairing,
    at: Save,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Save {
    Check,
    Write,
    Writing,
    Verify,
    Publish,
    Done,
}
impl FirstPair {
    pub fn new(pair: Pairing) -> Self {
        Self { pair, at: Save::Check }
    }
    /// One card operation per worker turn. The final rename cannot replace a file.
    pub fn step(&mut self, card: &dyn Files) -> Res<bool> {
        self.at = match self.at {
            Save::Check => match card.size(CTR_PAIR) {
                Err(Error::Missing) => Save::Write,
                Err(e) => return Err(e),
                Ok(_) => return Err(Error::Bad("PC already paired")),
            },
            Save::Write | Save::Writing => {
                self.at = Save::Writing;
                card.write(NEW_PAIR, &self.pair.0)?;
                Save::Verify
            }
            Save::Verify => {
                let read = Pairing::parse(card.read(NEW_PAIR, 1604)?)?;
                if self.pair.0 != read.0 {
                    return Err(Error::Bad("PC pairing write"));
                }
                Save::Publish
            }
            Save::Publish => {
                card.rename(NEW_PAIR, CTR_PAIR)?;
                Save::Done
            }
            Save::Done => Save::Done,
        };
        Ok(self.at == Save::Done)
    }
    pub fn discard(&self, card: &dyn Files) {
        if matches!(self.at, Save::Writing | Save::Verify | Save::Publish) {
            let _ = card.remove(NEW_PAIR);
        }
    }
    pub fn finish(self) -> Res<Pairing> {
        if self.at == Save::Done {
            Ok(self.pair)
        } else {
            Err(Error::Bad("PC not saved"))
        }
    }
}
impl Drop for Pairing {
    fn drop(&mut self) {
        self.0.fill(0);
        core::hint::black_box(&mut self.0);
    }
}
impl Pairing {
    pub fn read(card: &dyn Files) -> Res<Self> {
        // A shared card can belong to two different desktop installations.
        // The DS/DSi registration must never select the 3DS peer.
        Self::parse(card.read(CTR_PAIR, 1604)?)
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

#[cfg(test)]
mod first_tests {
    use super::*;
    use ft_base::{Mem, Mortal};

    fn card() -> Mem {
        let c = crate::tests::card();
        c.make_dir("/3ds/Fliptune/link").unwrap();
        c
    }
    fn make(seed: u8) -> Pairing {
        let mut data = alloc::vec![seed; 421];
        data[..4].copy_from_slice(b"DMW1");
        data.extend_from_slice(&digest(&data));
        Pairing::parse(data).unwrap()
    }
    #[test]
    fn failure_after_each_byte_and_retry() {
        for limit in 0..=make(3).0.len() + 3 {
            let disk = Mortal::new(card(), limit);
            let mut first = FirstPair::new(make(3));
            let mut published = false;
            for _ in 0..4 {
                match first.step(&disk) {
                    Ok(false) => {}
                    Ok(true) => {
                        published = true;
                        break;
                    }
                    Err(_) => break,
                }
            }
            if !published {
                assert_eq!(disk.card.size(CTR_PAIR), Err(Error::Missing));
                // Simulate a reboot, including any partial temp file.
                let mut retry = FirstPair::new(make(4));
                while !retry.step(&disk.card).unwrap() {}
            }
            assert_eq!(disk.card.size(NEW_PAIR), Err(Error::Missing));
            assert!(Pairing::read(&disk.card).unwrap().0 == make(if published { 3 } else { 4 }).0);
        }
    }
    #[test]
    fn registration_never_replaces_an_existing_or_damaged_file() {
        for old in [make(5).0.clone(), alloc::vec![1, 2, 3]] {
            for race in 0..4 {
                let c = card();
                let mut save = FirstPair::new(make(7));
                for _ in 0..race {
                    assert!(!save.step(&c).unwrap());
                }
                c.put(CTR_PAIR, old.clone());
                assert!((0..4).any(|_| save.step(&c).is_err()));
                save.discard(&c);
                assert!(save.finish().is_err());
                assert!(c.read(CTR_PAIR, 1604).unwrap() == old);
                assert_eq!(c.size(NEW_PAIR), Err(Error::Missing));
            }
        }
    }
    #[test]
    fn verify_before_publish_and_discard_on_cancel() {
        let c = card();
        let mut save = FirstPair::new(make(3));
        assert!(!save.step(&c).unwrap());
        assert!(!save.step(&c).unwrap());
        c.put(NEW_PAIR, make(4).0.clone());
        assert!(save.step(&c).is_err());
        save.discard(&c);
        assert_eq!(c.size(CTR_PAIR), Err(Error::Missing));
        assert_eq!(c.size(NEW_PAIR), Err(Error::Missing));
        for cancel in 0..4 {
            let mut save = FirstPair::new(make(4));
            for _ in 0..cancel {
                assert!(!save.step(&c).unwrap());
            }
            save.discard(&c);
            assert!(save.finish().is_err());
            assert_eq!(c.size(CTR_PAIR), Err(Error::Missing));
            assert_eq!(c.size(NEW_PAIR), Err(Error::Missing));
        }
    }
}
