// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::hands::{letters, Hands, FONTS};
use ft_base::Mem;
use ft_draw::Font;
use ft_link::{Invitations, Lan, SetupPhase, SetupRequest, View};

const LOCAL: Ipv4Addr = Ipv4Addr::new(192, 168, 144, 12);
const FIRST: Ipv4Addr = Ipv4Addr::new(192, 168, 144, 218);
const SECOND: Ipv4Addr = Ipv4Addr::new(192, 168, 144, 21);
const LONG: &str = "노을빛작업실데스크톱AB";
const RTL: &str = "حاسوب سارة";

fn start() -> (Hands<Page>, Worker, Mem) {
    let (ui, worker) = cable();
    let mut h = Hands::new(Page { begun: true, desk: Some(ui), ..Default::default() });
    h.demo.state = Playing::Paused;
    (h, worker, Mem::new())
}
fn show(w: &Worker, ip: Ipv4Addr) {
    let mut v = View::new(LOCAL);
    v.peer = ip;
    v.phase = Phase::Connected;
    w.cable.show(&v, false);
}
fn hello(w: &mut Worker, name: &str) {
    assert!(w.news.put(News::Hello(name.into())).is_ok());
}
fn announce(ip: Ipv4Addr, name: &str) -> Vec<u8> {
    [&b"DMP2"[..], &ip.octets(), &[name.len() as u8], name.as_bytes(), &[1, 2, 3]].concat()
}

#[test]
fn a_renamed_offer_needs_another_touch_and_is_never_remembered() {
    let lan = Lan { ip: LOCAL, mask: [255, 255, 255, 0].into() };
    let mut offers = Invitations::new(lan, SetupRequest::Search).unwrap();
    for ip in [FIRST, SECOND] {
        offers.see(ip, &announce(ip, "Studio"), 0).unwrap();
    }
    let (mut h, mut w, card) = start();
    w.cable.enrolling(LOCAL, Ipv4Addr::UNSPECIFIED, &offers.view);
    h.wait(&card, 160);
    h.frame(&card, Some(setup::cell(1).middle()), Keys(0));
    assert_eq!(h.page.pairing.focus(&offers.view), Some(SECOND));
    offers.see(SECOND, &announce(SECOND, LONG), 80).unwrap();
    w.cable.enrolling(LOCAL, Ipv4Addr::UNSPECIFIED, &offers.view);
    h.wait(&card, 240);
    assert_eq!(w.cable.selection(), None);
    assert_eq!(h.page.pairing.focus(&offers.view), Some(FIRST));
    h.tap(&card, setup::cell(1).middle());
    assert_eq!(offers.choose(w.cable.selection(), 500).unwrap().ip, SECOND);
    assert_eq!(offers.view.nickname(SECOND), Some(LONG));
    assert_eq!(offers.view.nickname(FIRST), None);
    for phase in [SetupPhase::Contacting, SetupPhase::Compare(2004), SetupPhase::Approval(2004), SetupPhase::Saving] {
        offers.view.phase = phase;
        w.cable.enrolling(LOCAL, SECOND, &offers.view);
        h.wait(&card, 240);
        assert_eq!(h.page.state.setup.as_ref().unwrap().nickname(SECOND), Some(LONG));
        assert!(h.page.peer_name.is_none() && h.page.known.is_empty() && h.demo.kept.is_empty());
        if phase == SetupPhase::Compare(2004) {
            for j in [10, 10, 1, 10, 10, 3, 11] {
                h.tap(&card, setup::pad(j).middle());
            }
            assert_eq!(w.cable.confirmation(), Some(2004));
        }
    }
    show(&w, SECOND);
    h.wait(&card, 240);
    assert_eq!(h.page.known, vec![(SECOND, String::new())]);
    hello(&mut w, RTL);
    h.wait(&card, 240);
    assert_eq!(h.page.peer_name.as_deref(), Some(RTL));
    assert_eq!(h.page.known, vec![(SECOND, RTL.into())]);
    for (_, bytes) in &h.demo.kept {
        assert!(!bytes.windows(LONG.len()).any(|v| v == LONG.as_bytes()));
    }
    assert!(card.paths().is_empty());
}

#[test]
fn an_authenticated_name_lives_for_the_connection_not_the_music() {
    let (mut h, mut w, card) = start();
    show(&w, FIRST);
    hello(&mut w, "Studio");
    h.wait(&card, 160);
    assert_eq!(h.page.peer_name.as_deref(), Some("Studio"));
    assert_eq!(h.page.known, vec![(FIRST, "Studio".into())]);
    let saved = h.demo.kept.len();
    assert!(w.news.put(News::Song(1, "Song".into(), "Artist".into(), String::new())).is_ok());
    h.wait(&card, 160);
    assert!(!h.page.air.title.is_empty());
    assert!(w.news.put(News::Bye).is_ok());
    h.wait(&card, 160);
    assert!(h.page.air.title.is_empty());
    assert_eq!(h.page.peer_name.as_deref(), Some("Studio"));
    assert_eq!(h.demo.kept.len(), saved);
    show(&w, SECOND);
    h.wait(&card, 160);
    assert!(h.page.peer_name.is_none());
    hello(&mut w, "Studio");
    h.wait(&card, 160);
    assert_eq!(h.page.known, vec![(SECOND, "Studio".into()), (FIRST, "Studio".into())]);
    hello(&mut w, LONG);
    h.wait(&card, 160);
    assert_eq!(h.page.known[0], (SECOND, LONG.into()));
    hello(&mut w, "");
    h.wait(&card, 160);
    assert_eq!(h.page.peer_name.as_deref(), Some(""));
    assert_eq!(h.page.known, vec![(SECOND, String::new()), (FIRST, "Studio".into())]);
    let stored = known(&h.demo.kept.last().unwrap().1);
    assert_eq!(stored, h.page.known);
    show(&w, FIRST);
    h.wait(&card, 160);
    assert_eq!(h.page.known[0], (FIRST, "Studio".into()));
    hello(&mut w, RTL);
    h.wait(&card, 160);
    w.cable.finish(Stop::End(End::Closed));
    h.wait(&card, 160);
    assert!(h.page.peer_name.is_none() && h.page.desk.is_none());
    assert_eq!(h.page.known[0], (FIRST, RTL.into()));
}

#[test]
fn old_records_keep_order_names_and_addresses_without_format_controls() {
    let mut data = Vec::new();
    let old = "0123456789ABCDEF0123456789ABCDEF";
    let unsafe_text = "\u{200e}Room\r\n\t\u{202e} 1\u{2069}\u{061c}\u{feff}";
    for (host, value) in [
        (1, old.as_bytes()),
        (2, old.as_bytes()),
        (3, unsafe_text.as_bytes()),
        (4, &[0xff, 0xfe][..]),
        (5, RTL.as_bytes()),
        (6, LONG.as_bytes()),
    ] {
        data.extend([192, 168, 144, host, value.len() as u8]);
        data.extend(value);
    }
    let saved = known(&data);
    assert_eq!(saved.len(), 6);
    for (j, name) in [old, old, "Room 1", "", RTL, LONG].into_iter().enumerate() {
        assert_eq!(saved[j].0.octets()[3], j as u8 + 1);
        assert_eq!(saved[j].1, name);
    }
    assert_eq!(known(&data[..data.len() - 1]).len(), 5);
    assert_eq!(pc_name(&"한".repeat(11)), "한".repeat(10));
    assert_eq!(pc_name("\u{200d}\u{200c}"), "");
    let (mut h, mut w, card) = start();
    show(&w, FIRST);
    hello(&mut w, unsafe_text);
    h.wait(&card, 160);
    assert_eq!(h.page.peer_name.as_deref(), Some("Room 1"));
    assert_eq!(known(&h.demo.kept.last().unwrap().1)[0].1, "Room 1");
}

#[test]
fn aliases_and_addresses_fit_the_actual_fonts_even_when_a_glyph_is_missing() {
    let t = letters(&FONTS);
    assert_eq!(LONG.len(), 32);
    for name in [LONG, RTL, "WWWWWWWWWWWWWWWW", "امتحان", "Fliptune 🪗", "מחשב שולחן"] {
        assert_eq!(ft_link::nickname(name), Some(name));
        let f = kit::fit(&t, &[Font::Title, Font::Body, Font::Small], 190., name);
        assert!((1..=190).contains(&t.width(f, name)));
        assert_eq!(kit::fitting(&t, f, name, 190.), name);
    }
    assert!(t.width(Font::Small, "192.168.255.254") as f32 <= setup::cell(0).w - 7.);
}
