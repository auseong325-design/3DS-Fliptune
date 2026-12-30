// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::hands::Hands;
use core::sync::atomic::Ordering::Acquire;
use ft_base::{Files, Mem};
use ft_view::model::{Eye, Seeing};

const LOCAL: Ipv4Addr = Ipv4Addr::new(192, 168, 144, 2);
const PC: Ipv4Addr = Ipv4Addr::new(192, 168, 144, 218);
const OTHER: Ipv4Addr = Ipv4Addr::new(192, 168, 144, 110);

fn active(view: &SetupView, local: Ipv4Addr) -> (Hands<Page>, Worker, Mem) {
    let card = Mem::new();
    let (d, worker) = cable();
    worker.cable.enrolling(local, if view.qr { PC } else { Ipv4Addr::UNSPECIFIED }, view);
    let mut h = Hands::new(Page { begun: true, desk: Some(d), ..Page::default() });
    h.demo.state = Playing::Paused;
    h.wait(&card, 120);
    (h, worker, card)
}

#[test]
fn every_address_and_button_is_reachable_without_overlaps() {
    let mut view = SetupView::default();
    let mut controls = Controls::default();
    let mut hits = vec![QR, SD, MAIN];
    for i in 0..6 {
        let rect = cell(i);
        assert!(rect.w >= 32. && rect.h >= 28. && rect.x + rect.w <= 320. && rect.y + rect.h <= 150.);
        for old in &hits {
            assert!(
                rect.x >= old.x + old.w
                    || old.x >= rect.x + rect.w
                    || rect.y >= old.y + old.h
                    || old.y >= rect.y + rect.h
            );
        }
        hits.push(rect);
        view.peers.push([192, 168, 0, i as u8 + 1].into());
        for &ip in &view.peers {
            for arrow in [Keys::LEFT, Keys::RIGHT, Keys::UP, Keys::DOWN] {
                controls.selected = Some(ip);
                assert_eq!(controls.navigate(&view, arrow), i != 0);
                assert!(view.peers.contains(&controls.selected.unwrap()));
            }
        }
    }
}

#[test]
fn old_sd_pair_or_bad_card_never_starts_an_enrollment() {
    let mut data = vec![0; 69];
    data[..4].copy_from_slice(b"DMW1");
    // Checksum of a synthetic card with a one-byte mock certificate.
    data[37..].copy_from_slice(&[
        89, 90, 167, 17, 169, 3, 28, 117, 4, 238, 193, 27, 232, 115, 2, 194, 174, 190, 10, 219, 159, 198, 232, 157, 48,
        119, 81, 178, 214, 178, 37, 252,
    ]);
    for (bytes, stop) in [(data, Stop::Ready), (vec![23; 64], Stop::Damaged)] {
        let card = Mem::new();
        card.put(ft_link::CTR_PAIR, bytes.clone());
        let mut h = Hands::new(Page::default());
        h.wait(&card, 1400);
        assert_eq!(h.page.state.stop, stop);
        assert!(h.page.desk.is_none() && h.page.state.setup.is_none() && h.page.reader.is_none());
        assert_eq!(card.read(ft_link::CTR_PAIR, 1604).unwrap(), bytes);
    }
}

#[test]
fn candidate_or_code_change_cannot_redirect_a_touch_or_held_key() {
    let mut view = SetupView { peers: vec![PC, OTHER], ..Default::default() };
    let (mut h, w, card) = active(&view, LOCAL);
    h.frame(&card, Some(cell(0).middle()), Keys(0));
    view.peers.swap(0, 1);
    w.cable.enrolling(LOCAL, Ipv4Addr::UNSPECIFIED, &view);
    h.wait(&card, 250);
    assert_eq!(w.cable.selection(), None);
    assert_eq!(h.page.pairing.selected, Some(PC));
    h.tap(&card, cell(0).middle());
    assert_eq!(w.cable.selection(), Some(OTHER));
    h.press(&card, Keys::A);
    assert_eq!(w.cable.selection(), None);
    view.phase = SetupPhase::Compare(7);
    w.cable.enrolling(LOCAL, OTHER, &view);
    for _ in 0..24 {
        h.frame(&card, None, Keys::A);
    }
    h.wait(&card, 250);
    assert_eq!(w.cable.confirmation(), None);
    h.frame(&card, Some(KEYS[1].middle()), Keys(0));
    view.phase = SetupPhase::Compare(0);
    w.cable.enrolling(LOCAL, OTHER, &view);
    h.wait(&card, 260);
    assert_eq!(w.cable.confirmation(), None);
    h.press(&card, Keys::START);
    assert_eq!(w.cable.confirmation(), None);
    for _ in 0..6 {
        h.tap(&card, pad(10).middle());
    }
    assert_eq!(w.cable.confirmation(), None);
    h.press(&card, Keys::A);
    assert_eq!(w.cable.confirmation(), Some(0));
    h.press(&card, Keys::A);
    assert_eq!(w.cable.confirmation(), None);
    assert!(h.demo.kept.is_empty() && card.paths().is_empty());
}

#[test]
fn expired_choice_needs_a_fresh_press_before_comparison_and_handover() {
    let lan = ft_link::Lan { ip: LOCAL, mask: [255, 255, 255, 0].into() };
    let mut offers = ft_link::Invitations::new(lan, SetupRequest::Search).unwrap();
    let offer = |ip: Ipv4Addr| [&b"DMP1"[..], &ip.octets(), &[1, 2, 3]].concat();
    offers.see(PC, &offer(PC), 0).unwrap();
    offers.see(OTHER, &offer(OTHER), 5000).unwrap();
    let (mut h, w, card) = active(&offers.view, LOCAL);
    h.press(&card, Keys::A);
    let picked = w.cable.selection();
    assert_eq!(picked, Some(PC));
    assert!(offers.choose(picked, 6000).is_none());
    w.cable.enrolling(LOCAL, Ipv4Addr::UNSPECIFIED, &offers.view);
    h.wait(&card, 160);
    assert_eq!(h.page.pairing.selected, Some(OTHER));
    assert!(h.page.pairing.browsing(&h.page.state, &offers.view));
    assert!(w.cable.selection().is_none());
    h.tap(&card, MAIN.middle());
    let picked = w.cable.selection();
    assert_eq!(picked, Some(OTHER));
    assert!(offers.choose(picked, 11_000).is_none());
    // The next refresh brings that same address straight back. No visual
    // change reached the page, but no choice should repeat automatically.
    offers.see(OTHER, &offer(OTHER), 11_100).unwrap();
    w.cable.enrolling(LOCAL, Ipv4Addr::UNSPECIFIED, &offers.view);
    h.wait(&card, 2200);
    assert!(h.page.pairing.browsing(&h.page.state, &offers.view));
    assert!(w.cable.selection().is_none());
    h.press(&card, Keys::A);
    assert_eq!(offers.choose(w.cable.selection(), 13_500).unwrap().ip, OTHER);
    w.cable.enrolling(LOCAL, OTHER, &offers.view);
    h.wait(&card, 160);
    assert_eq!(h.page.state.phase, Phase::Connecting);
    offers.view.phase = SetupPhase::Compare(10_002);
    w.cable.enrolling(LOCAL, OTHER, &offers.view);
    h.wait(&card, 180);
    for i in [10, 0, 10, 10, 10, 2, 9, 1, 11] {
        h.tap(&card, pad(i).middle());
    }
    assert_eq!(w.cable.confirmation(), Some(10_002));
    for phase in [SetupPhase::Approval(10_002), SetupPhase::Saving] {
        offers.view.phase = phase;
        w.cable.enrolling(LOCAL, OTHER, &offers.view);
        h.wait(&card, 180);
        h.press(&card, Keys::A);
        assert!(w.cable.confirmation().is_none() && h.demo.kept.is_empty());
    }
    let mut v = ft_link::View::new(LOCAL);
    v.peer = OTHER;
    for phase in [Phase::Connecting, Phase::Handshake, Phase::SignIn, Phase::Connected] {
        v.phase = phase;
        w.cable.show(&v, false);
        h.wait(&card, 200);
        assert!(h.page.state.setup.is_none() && h.page.desk.is_some());
        assert_eq!(h.page.state.phase, phase);
    }
    assert_eq!(h.page.known, vec![(OTHER, String::new())]);
    h.press(&card, Keys::X);
    assert!(h.page.remote && !w.cable.stop.load(Acquire));
}

#[test]
fn no_wifi_after_a_valid_scan_keeps_only_the_destination_on_the_retry_screen() {
    let qr = SetupView { qr: true, ..Default::default() };
    let (mut h, w, card) = active(&qr, Ipv4Addr::UNSPECIFIED);
    w.cable.finish(Stop::End(End::Network));
    h.wait(&card, 300);
    assert_eq!(h.page.state.peer, PC);
    assert_eq!(h.page.state.setup, Some(qr));
    assert!(h.page.desk.is_none() && h.page.known.is_empty());
    assert!(h.demo.kept.is_empty() && card.paths().is_empty());
    h.press(&card, Keys::X);
    assert!(h.page.reader.is_some());
    h.page.leave(&mut h.wishes);
}

#[test]
fn camera_remains_available_through_missing_worker_and_link_errors() {
    for error in [None, Some(End::Timeout), Some(End::Network), Some(End::Auth), Some(End::Tls)] {
        let (mut h, w, card) = active(&SetupView::default(), Ipv4Addr::UNSPECIFIED);
        if let Some(end) = error {
            w.cable.finish(Stop::End(end));
            h.wait(&card, 200);
        } else {
            h.wait(&card, 24_200);
            assert!(w.cable.stop.load(Acquire));
        }
        assert_eq!(h.page.state.stop, Stop::End(error.unwrap_or(End::Timeout)));
        assert!(h.page.desk.is_none());
        h.tap(&card, QR.middle());
        assert!(h.page.reader.is_some() && !h.page.may_dim());
        let mut out = Vec::new();
        h.page.hand_in(&mut out);
        assert!(matches!(&out[..], [Intent::Eye(Eye::Off)]));
        assert!(h.page.reader.is_none() && !h.page.begun);
        h.page.leave(&mut out);
        assert_eq!(out.len(), 1);
    }
}

// This is the only test using the real worker slot. Other tests use isolated
// cables, so a concurrent test cannot consume an invitation by mistake.
#[test]
fn first_visit_sd_help_cancel_camera_retry_approval_and_live_link() {
    let card = Mem::new();
    let mut h = Hands::new(Page::default());
    h.wait(&card, 500);
    let first = port::take().unwrap();
    assert!(matches!(first.setup, Some(SetupRequest::Search)));
    h.tap(&card, SD.middle());
    assert!(first.cable.stop.load(Acquire));
    assert!(h.page.sd_guide && !h.page.after_pairing);
    h.press(&card, Keys::Y);
    assert!(h.page.after_pairing);
    h.press(&card, Keys::B);
    assert!(!h.page.after_pairing && !h.page.back());
    h.press(&card, Keys::A);
    h.wait(&card, 1500);
    assert!(h.page.again && h.page.sd_guide && h.page.desk.is_none());
    h.press(&card, Keys::B);
    let second = port::take().unwrap();
    assert!(matches!(second.setup, Some(SetupRequest::Search)));
    h.press(&card, Keys::X);
    assert!(second.cable.stop.load(Acquire));
    h.press(&card, Keys::B);
    let third = port::take().unwrap();
    assert!(matches!(third.setup, Some(SetupRequest::Search)));
    third.cable.finish(Stop::End(End::Timeout));
    h.wait(&card, 200);
    h.tap(&card, MAIN.middle());
    let fourth = port::take().unwrap();
    assert!(matches!(fourth.setup, Some(SetupRequest::Search)));
    h.demo.seeing = Seeing::Yes(1);
    h.press(&card, Keys::X);
    assert!(fourth.cable.stop.load(Acquire));
    *h.demo.shot.borrow_mut() = Some(scanner::tests::frame("FT3:1:192.168.144.218:bad:ticket", false));
    h.wait(&card, 3200);
    assert!(port::take().is_none() && h.page.reader.is_some());
    h.demo.seeing = Seeing::Yes(2);
    *h.demo.shot.borrow_mut() = Some(scanner::tests::frame(&scanner::tests::ticket(), false));
    h.wait(&card, 4100);
    let w = port::take().unwrap();
    assert!(matches!(w.setup, Some(SetupRequest::Qr(ref t)) if t.ip() == PC));
    assert_eq!(h.page.state.peer, PC);
    assert!(h.page.state.setup.as_ref().is_some_and(|view| view.qr));
    assert!(h.page.reader.is_none());
    assert_eq!(h.wishes.iter().filter(|i| matches!(i, Intent::Eye(Eye::Off))).count(), 2);
    let mut qr = SetupView { phase: SetupPhase::Approval(44007), qr: true, ..Default::default() };
    w.cable.enrolling(LOCAL, PC, &qr);
    h.wait(&card, 220);
    h.press(&card, Keys::A);
    h.tap(&card, KEYS[1].middle());
    assert!(w.cable.confirmation().is_none());
    assert!(h.demo.kept.is_empty() && h.page.known.is_empty() && card.paths().is_empty());
    qr.phase = SetupPhase::Saving;
    w.cable.enrolling(LOCAL, PC, &qr);
    h.wait(&card, 220);
    h.press(&card, Keys::B);
    assert!(!h.page.back() && !w.cable.stop.load(Acquire));
    let mut connected = ft_link::View::new(LOCAL);
    connected.peer = PC;
    connected.phase = Phase::Connected;
    w.cable.show(&connected, false);
    h.wait(&card, 240);
    assert!(h.page.state.linked() && h.page.state.setup.is_none() && h.page.desk.is_some());
    assert_eq!(h.page.known, vec![(PC, String::new())]);
    assert_eq!(h.demo.kept.last().unwrap().1, [192, 168, 144, 218, 0]);
    assert!(card.paths().is_empty());
}

#[test]
fn wrong_digits_cannot_approve_and_three_misses_retire_the_request() {
    let view = SetupView { phase: SetupPhase::Compare(123_456), ..SetupView::default() };
    let (mut h, w, card) = active(&view, LOCAL);
    for attempt in 1..=3 {
        for _ in 0..6 {
            h.press(&card, Keys::A);
        }
        h.press(&card, Keys::START);
        assert_eq!(w.cable.confirmation(), None);
        if attempt < 3 {
            assert_eq!(h.page.pairing.code.errors, attempt);
            assert_eq!(h.page.pairing.code.len, 0);
        }
    }
    assert!(w.cable.stop.load(Acquire));
    assert!(card.paths().is_empty());
}

#[test]
fn code_pad_works_without_touch_and_never_uses_unfilled_slots() {
    let mut code = Code::default();
    assert_eq!(code.edit(11), None);
    for key in [Keys::UP, Keys::RIGHT] {
        assert!(code.navigate(key));
    }
    assert_eq!(code.focus, 10);
    for _ in 0..5 {
        assert_eq!(code.edit(code.focus), None);
    }
    assert_eq!(code.edit(11), None);
    code.navigate(Keys::DOWN);
    assert_eq!(code.edit(code.focus), None);
    assert_eq!(code.edit(code.focus), Some(2));
    assert_eq!(code.digits, [0; 6]);
}
