// SPDX-License-Identifier: MIT
use super::*;
use crate::{FirstPair, CTR_PAIR};
use alloc::{format, string::String, vec};
use ft_base::Files;

const IP: Ipv4Addr = Ipv4Addr::new(192, 168, 123, 45);
const LAN: Lan = Lan { ip: Ipv4Addr::new(192, 168, 123, 3), mask: Ipv4Addr::new(255, 255, 255, 0) };
const CERT: &[u8] = b"fixture certificate";

fn packet(ip: Ipv4Addr) -> Vec<u8> {
    [b"DMP1" as &[u8], &ip.octets(), CERT].concat()
}

fn qr(ip: Ipv4Addr) -> String {
    let pin: String = digest(CERT).iter().map(|b| format!("{b:02X}")).collect();
    format!("FT3:1:{ip}:{pin}:{}", "AF".repeat(16))
}

#[test]
fn camera_accepts_only_this_app_and_current_local_lan() {
    let valid = qr(IP);
    assert_eq!(Invitation::parse(valid.as_bytes()).unwrap().ip(), IP);
    for end in 0..valid.len() {
        assert!(Invitation::parse(&valid.as_bytes()[..end]).is_err());
    }
    for data in [
        valid.replace("FT3:1:", "FT3:2:"),
        valid.replace("FT3:", "http://"),
        valid.replace(&"AF".repeat(16), &"00".repeat(16)),
        valid.replace("AF", "x1"),
        format!("{valid}:"),
        format!("{valid}\0"),
        qr(Ipv4Addr::LOCALHOST),
        qr(Ipv4Addr::new(1, 2, 3, 4)),
    ] {
        assert!(Invitation::parse(data.as_bytes()).is_err());
    }
    for ip in [LAN.ip, Ipv4Addr::new(192, 168, 123, 0), Ipv4Addr::new(192, 168, 123, 255), Ipv4Addr::new(10, 0, 0, 3)] {
        let ticket = Invitation::parse(qr(ip).as_bytes()).unwrap();
        assert!(matches!(Invitations::new(LAN, SetupRequest::Qr(ticket)), Err(End::Network)));
    }
}

#[test]
fn discovery_is_bounded_fresh_and_does_not_replace_a_visible_certificate() {
    let mut s = Invitations::new(LAN, SetupRequest::Search).unwrap();
    let offer = packet(IP);
    let other = Ipv4Addr::new(192, 168, 123, 9);
    s.see(other, &offer, 0).unwrap();
    s.see(LAN.ip, &packet(LAN.ip), 0).unwrap();
    s.see(IP, &offer[..8], 0).unwrap();
    let mut extra = offer.clone();
    extra.resize(MAX_OFFER + 1, 0);
    s.see(IP, &extra, 0).unwrap();
    assert!(s.view.peers.is_empty());
    s.see(IP, &offer, 10).unwrap();
    s.see(IP, &offer, 20).unwrap();
    s.see(IP, &offer[..9], 4000).unwrap();
    assert_eq!(s.view.peers, [IP]);
    assert_eq!(s.offers[0].certificate(), CERT);
    for last in 5..20 {
        let ip = Ipv4Addr::new(192, 168, 123, last);
        s.see(ip, &packet(ip), 4100).unwrap();
    }
    assert_eq!(s.view.peers.len(), PEERS);
    assert!(s.choose(None, 4200).is_none());
    assert!(s.choose(Some(IP), FRESH_MS + 20).is_none());
    assert_eq!(s.view.peers.len(), PEERS - 1);
    s.expire(4100 + FRESH_MS);
    assert!(s.view.peers.is_empty());
    s.see(IP, &offer, 12000).unwrap();
    assert_eq!(s.choose(Some(IP), 12001).unwrap().ip, IP);
    assert!(s.choose(Some(IP), 12002).is_none());
}

#[test]
fn qr_uses_only_the_scanned_address_and_certificate() {
    let ticket = Invitation::parse(qr(IP).as_bytes()).unwrap();
    let mut s = Invitations::new(LAN, SetupRequest::Qr(ticket)).unwrap();
    let other = Ipv4Addr::new(192, 168, 123, 9);
    s.see(other, &packet(other), 1).unwrap();
    s.see(IP, &packet(IP)[..10], 2).unwrap();
    assert!(s.choose(Some(other), 2).is_none());
    assert!(s.view.peers.is_empty());
    s.see(IP, &packet(IP), 3).unwrap();
    assert_eq!(s.choose(None, 4).unwrap().certificate(), CERT);
}

struct Pipe {
    incoming: Vec<u8>,
    sent: Vec<u8>,
    ready: bool,
    blocked: bool,
}
impl Wire for Pipe {
    fn handshake(&mut self) -> Res<bool> {
        Ok(core::mem::replace(&mut self.ready, true))
    }
    fn send(&mut self, data: &[u8]) -> Res<usize> {
        self.blocked = !self.blocked;
        let n = if self.blocked { 0 } else { data.len().min(3) };
        self.sent.extend_from_slice(&data[..n]);
        Ok(n)
    }
    fn recv(&mut self, data: &mut [u8]) -> Res<usize> {
        self.blocked = !self.blocked;
        let n = if self.blocked { 0 } else { data.len().min(2).min(self.incoming.len()) };
        data[..n].copy_from_slice(&self.incoming[..n]);
        self.incoming.drain(..n);
        Ok(n)
    }
}
fn session(scanned: bool) -> Enrollment<Pipe> {
    let request =
        if scanned { SetupRequest::Qr(Invitation::parse(qr(IP).as_bytes()).unwrap()) } else { SetupRequest::Search };
    let mut s = Invitations::new(LAN, request).unwrap();
    s.see(IP, &packet(IP), 0).unwrap();
    let pc = s.choose((!scanned).then_some(IP), 1).unwrap();
    let wire = Pipe {
        incoming: [b"DMC1" as &[u8], &[4; 16], b"DMW1", &[8; 32]].concat(),
        sent: vec![],
        ready: false,
        blocked: false,
    };
    s.start(wire, pc, [5; 16], 0).unwrap()
}
#[test]
fn partial_transfers_approval_and_card_reload() {
    for scanned in [false, true] {
        let mut s = session(scanned);
        let mut compared = false;
        for now in 1..500 {
            if let SetupPhase::Compare(code) = s.phase() {
                assert!(!scanned && !compared);
                assert!(code < 1_000_000);
                assert!(!s.confirm(code + 1));
                assert_eq!(s.wire.incoming.len(), 36);
                assert!(s.confirm(code));
                assert!(!s.confirm(code));
                compared = true;
            }
            s.step(now).unwrap();
            if s.phase() == SetupPhase::Saving {
                break;
            }
        }
        assert_eq!(compared, !scanned);
        assert_eq!(s.phase(), SetupPhase::Saving);
        assert_eq!(&s.wire.sent[..4], b"DMP1");
        assert_eq!(s.wire.sent[4..20], [if scanned { 0xAF } else { 0 }; 16]);
        assert_eq!(s.wire.sent[20..36], [5; 16]);
        assert_eq!(&s.wire.sent[36..], if scanned { &[][..] } else { &b"DMY1"[..] });
        let card = crate::tests::card();
        card.make_dir("/3ds/Fliptune/link").unwrap();
        let mut first = FirstPair::new(s.finish().unwrap());
        for _ in 0..3 {
            assert!(!first.step(&card).unwrap());
            assert_eq!(card.size(CTR_PAIR), Err(Error::Missing));
        }
        assert!(first.step(&card).unwrap());
        let stored = Pairing::read(&card).unwrap();
        assert_eq!(stored.origin(), first.finish().unwrap().origin());
        assert_eq!(stored.certificate(), CERT);
        assert_eq!(stored.login()[4..], [8; 32]);
    }
}
#[test]
fn registration_requires_approval_before_deadline() {
    let mut s = session(false);
    for now in 1..300 {
        s.step(now).unwrap();
    }
    assert!(matches!(s.phase(), SetupPhase::Compare(_)));
    assert!(matches!(s.step(50_000), Err(End::Timeout)));
    assert_eq!(s.wire.sent.len(), 36);
    assert!(s.finish().is_err());
    let mut s = session(true);
    assert!(matches!(s.step(18_000), Err(End::Timeout)));
    assert!(s.finish().is_err());
    for bad in [0, 4, 20, 24] {
        let mut s = session(true);
        let end = match bad {
            4 => 20,
            24 => 56,
            _ => bad + 4,
        };
        s.wire.incoming[bad..end].fill(0);
        assert!((0..500).any(|now| matches!(s.step(now), Err(End::Auth))));
        assert!(s.finish().is_err());
    }
}

fn named(ip: Ipv4Addr, label: &[u8]) -> Vec<u8> {
    [b"DMP2" as &[u8], &ip.octets(), &[label.len() as u8], label, CERT].concat()
}
#[test]
fn duplicate_names_do_not_replace_addresses_or_select_them() {
    let other = Ipv4Addr::new(192, 168, 123, 9);
    let mut s = Invitations::new(LAN, SetupRequest::Search).unwrap();
    for ip in [IP, other] {
        s.see(ip, &named(ip, "별빛 작업실".as_bytes()), 1).unwrap();
        assert_eq!(s.view.nickname(ip), Some("별빛 작업실"));
    }
    assert_eq!(s.view.peers.len(), 2);
    assert_eq!(s.view.names.len(), 2);
    assert!(s.choose(None, 1).is_none());
    let mut wrong = named(other, b"New label");
    wrong.push(7);
    s.see(other, &wrong, 2).unwrap();
    assert_eq!(s.view.nickname(other), Some("별빛 작업실"));
    s.see(IP, &named(IP, b"Studio"), 2).unwrap();
    assert_eq!(s.view.nickname(IP), Some("Studio"));
    s.see(IP, &packet(IP), 3).unwrap();
    assert!(s.view.nickname(IP).is_none());
    s.see(IP, &named(IP, b"Desk"), 4).unwrap();
    assert_eq!(s.choose(Some(other), 5).unwrap().ip, other);
    assert_eq!(s.view.names.len(), 1);
    assert_eq!(s.view.nickname(other), Some("별빛 작업실"));
    assert!(s.view.nickname(IP).is_none());
}

#[test]
fn named_discovery_uses_the_same_certificate_and_registration() {
    let qr = Invitation::parse(qr(IP).as_bytes()).unwrap();
    let mut s = Invitations::new(LAN, SetupRequest::Qr(qr)).unwrap();
    let offer = named(IP, "작업실".as_bytes());
    s.see(IP, &offer, 0).unwrap();
    assert_eq!(s.view.nickname(IP), Some("작업실"));
    s.expire(FRESH_MS);
    assert!(s.view.names.is_empty());
    s.see(IP, &offer, FRESH_MS + 1).unwrap();
    assert_eq!(s.choose(None, FRESH_MS + 1).unwrap().certificate(), CERT);
}
#[test]
fn nickname_limits_match_the_old_hello_buffer() {
    for value in ["1234567890123456", "가나다라마바사아자차12", "أغاني", "노을 PC", "Desk 🐦"] {
        assert_eq!(nickname(value), Some(value));
    }
    assert_eq!(nickname("  Fliptune  "), Some("Fliptune"));
    let mut s = Invitations::new(LAN, SetupRequest::Search).unwrap();
    for value in [
        "",
        "  ",
        "12345678901234567",
        "가나다라마바사아자차카",
        "pc\n",
        "p\0c",
        "a\u{200b}b",
        "p\u{202e}c",
        "p\u{2068}c",
        "p\u{061c}c",
        "a\u{feff}",
        "\u{200c}\u{200d}",
    ] {
        assert!(nickname(value).is_none());
        s.see(IP, &named(IP, value.as_bytes()), 0).unwrap();
    }
    s.see(IP, &named(IP, &[0xff]), 0).unwrap();
    let mut bad = named(IP, b"name");
    bad[8] = 255;
    s.see(IP, &bad, 0).unwrap();
    bad[8] = 4;
    s.see(IP, &bad[..13], 0).unwrap();
    bad = packet(IP);
    bad.resize(8 + MAX_DER + 1, 0);
    s.see(IP, &bad, 0).unwrap();
    assert!(s.view.peers.is_empty() && s.view.names.is_empty());
    bad = named(IP, "가나다라마바사아자차12".as_bytes());
    bad.resize(MAX_OFFER, 0);
    s.see(IP, &bad, 0).unwrap();
    assert_eq!(s.view.peers, [IP]);
    assert_eq!(s.choose(Some(IP), 1).unwrap().certificate().len(), MAX_DER);
}
