// SPDX-License-Identifier: GPL-3.0-only
//! A page with a mailbox, no worker thread or sockets.
use super::*;
use core::sync::atomic::Ordering::Acquire;
use ft_view::demo::Demo;

struct Hand {
    page: Page,
    worker: Worker,
    demo: Demo,
    now: u64,
    out: Vec<Intent>,
}
impl Hand {
    fn new(phase: Phase) -> Self {
        let (desk, worker) = cable();
        *worker.cable.state.get().unwrap() =
            State { phase, stop: Stop::Waiting, local: [127, 0, 0, 2].into(), ..State::default() };
        let mut h = Hand {
            page: Page { begun: true, desk: Some(desk), ..Page::default() },
            worker,
            demo: Demo::default(),
            now: 0,
            out: Vec::new(),
        };
        h.frame(Keys(0), None);
        h
    }
    fn frame(&mut self, keys: Keys, touch: Option<(f32, f32)>) -> bool {
        self.now += 16;
        let m = Moment { model: &self.demo, dt: 0.016, time: 0., tilt: (0., 0.), depth: 1. };
        let i = Input { now: self.now, dt: 16, keys, touch, ..Input::default() };
        self.page.step(&m, &i, &mut self.out)
    }
    fn release(&mut self) {
        self.frame(Keys(0), None);
        self.frame(Keys(0), None);
    }
    fn key(&mut self, key: Keys) {
        self.frame(key, None);
        self.release();
    }
    fn down(&mut self, at: (f32, f32)) {
        self.frame(Keys(0), Some(at));
        self.frame(Keys(0), Some((at.0 + 2., at.1 - 1.)));
    }
    fn has(&self, button: Button) -> bool {
        self.page.hit().iter().any(|(b, _)| *b == button)
    }
}

#[test]
fn pairing_check_is_a_read_only_step() {
    let mut h = Hand::new(Phase::Ended);
    h.worker.cable.finish(Stop::End(End::Unpaired));
    h.release();
    assert!(h.has(Link) && !h.has(Known));
    h.key(Keys::Y);
    assert!(h.page.after_pairing && h.page.desk.is_none());
    h.key(Keys::B);
    assert!(!h.page.after_pairing && !h.page.back());
    h.down((80., 174.));
    h.release();
    assert!(h.page.after_pairing && h.page.desk.is_none());
    h.key(Keys::A);
    assert!(h.page.check.is_some() && !h.has(Link));
    h.key(Keys::A);
    assert!(h.page.desk.is_none());
    assert_eq!(h.out.iter().filter(|i| matches!(i, Intent::Work(_))).count(), 1);
    h.now += 8500;
    h.release();
    assert_eq!(h.page.state.stop, Stop::Card);
    assert!(h.has(Link) && !h.has(Known));
}
/// The slip was empty for two pictures and written on again, with a card that answers at once.
#[test]
fn a_second_check_can_be_read() {
    let mut h = Hand::new(Phase::Ended);
    h.worker.cable.finish(Stop::End(End::Unpaired));
    h.release();
    h.key(Keys::A);
    let since = h.now;
    let card = ft_base::Mem::new();
    let bench = work::Bench::new(&card, (true, true), ft_base::Date::default(), 0, false);
    for i in h.out.drain(..) {
        if let Intent::Work(w) = i {
            w.step(&bench);
        }
    }
    while h.page.state.stop == Stop::Reading {
        h.frame(Keys(0), None);
        assert!(h.now < since + 400);
    }
    assert!(h.now > since + 200);
    assert!(h.page.again, "show the answer to Check SD, not the initial setup screen");
    h.now += 3000;
    h.release();
    assert!(h.page.again && h.has(Link) && h.page.desk.is_none());
    h.key(Keys::Y);
    assert!(h.page.after_pairing && !h.page.again);
    assert_eq!(h.page.state.stop, Stop::End(End::Unpaired));
}

#[test]
fn keep_bad_address_for_correction_and_back_out_one_layer() {
    let mut h = Hand::new(Phase::Discovery);
    assert!(!h.has(Known));
    h.key(Keys::A);
    assert!(h.page.desk.is_some());
    h.key(Keys::Y);
    h.key(Keys::UP);
    h.key(Keys::A);
    assert_eq!(h.worker.cable.address.get().unwrap().take().as_deref(), Some("127.0.0.2"));
    h.worker.cable.state.get().unwrap().stop = Stop::Address;
    h.release();
    assert_eq!(h.page.address, Some([127, 0, 0, 2]));
    h.down((254., 49.));
    h.release();
    assert_eq!(h.page.address, Some([127, 0, 0, 3]));
    h.key(Keys::B);
    assert!(h.page.address.is_none() && !h.page.back() && h.page.desk.is_some());
    h.key(Keys::B);
    assert!(h.worker.cable.stop.load(Acquire) && !h.page.back() && h.page.desk.is_none());
    h.key(Keys::B);
    assert!(h.page.back());
}

#[test]
fn cancel_only_one_file_then_disconnect() {
    for phase in [Phase::Receiving, Phase::Sending, Phase::Matching] {
        let mut h = Hand::new(phase);
        h.down((82., 174.));
        h.release();
        assert!(h.worker.cable.cancel.swap(false, core::sync::atomic::Ordering::AcqRel));
        h.key(Keys::A);
        h.key(Keys::X);
        assert!(!h.worker.cable.cancel.load(Acquire));
        assert!(!h.worker.cable.stop.load(Acquire));
        assert!(!h.out.iter().any(|i| matches!(i, Intent::Toggle)));
        h.worker.cable.state.get().unwrap().phase = Phase::Connected;
        h.release();
        assert!(!h.page.cancelling && h.page.desk.is_some());
        h.down((228., 175.));
        h.release();
        assert!(h.worker.cable.stop.load(Acquire));
        assert!(!h.page.back());
        assert_eq!(h.page.state.stop, Stop::End(End::Closed));
    }
}

#[test]
fn a_new_file_or_a_lost_link_does_not_inherit_a_touch() {
    let mut h = Hand::new(Phase::Receiving);
    h.down((80., 175.));
    h.worker.cable.state.get().unwrap().file = "next".into();
    h.release();
    assert!(!h.worker.cable.cancel.load(Acquire));
    h.down((230., 175.));
    h.worker.cable.finish(Stop::End(End::Network));
    h.release();
    assert!(!h.out.iter().any(|i| matches!(i, Intent::Work(_))));
    assert!(h.page.desk.is_none());
}

#[test]
fn saved_choices_close_if_discovery_finishes() {
    let mut h = Hand::new(Phase::Discovery);
    h.page.known.push(([127, 0, 0, 3].into(), "Studio".into()));
    h.key(Keys::X);
    assert!(h.page.sheet.is_some());
    h.worker.cable.state.get().unwrap().phase = Phase::Connecting;
    h.release();
    assert!(h.page.sheet.is_none());
    assert!(h.worker.cable.address.get().unwrap().is_none());
}

#[test]
fn pending_play_is_unique_and_does_not_survive_disconnect() {
    for stop in [Stop::Home, Stop::End(End::Lid), Stop::End(End::Timeout)] {
        let mut h = Hand::new(Phase::Connected);
        h.page.resume = port::Resume { path: "not-on-this-card".into(), at: 7000, ..Default::default() };
        h.key(Keys::Y);
        h.key(Keys::Y);
        assert_eq!(h.page.queue.len(), 1);
        h.key(Keys::X);
        h.worker.news.put(News::Note("Message".into(), true)).ok();
        h.release();
        assert!(h.page.note.is_some());
        h.worker.cable.finish(stop.clone());
        h.release();
        assert_eq!(h.page.state.stop, stop);
        assert!(h.page.queue.is_empty() && h.page.resume.path.is_empty());
        assert!(h.page.note.is_none() && !h.page.remote && !h.page.back());
        assert!(h.has(Link) && !h.has(Resume));
        assert_eq!(h.out.iter().filter(|i| matches!(i, Intent::Attenuate(0))).count(), 1);
    }
}

#[test]
fn no_flight_or_idle_redraw_with_motion_off() {
    let mut h = Hand::new(Phase::Matching);
    h.demo.settings[Setting::Motion as usize] = 0;
    h.demo.state = Playing::Paused;
    let f = h.page.flight;
    for _ in 0..100 {
        h.frame(Keys(0), None);
    }
    assert_eq!(h.page.flight, f);
    assert_eq!(h.page.plug, 1.);
    assert!(!h.frame(Keys(0), None));
}

#[test]
fn interruption_precedes_stale_commands_and_the_previous_file_result() {
    let mut h = Hand::new(Phase::Receiving);
    {
        let mut s = h.worker.cable.state.get().unwrap();
        s.file = "next".into();
        s.last = Some(ft_link::Status::OkStatus);
    }
    h.release();
    h.worker.news.put(News::Do(Intent::Toggle)).ok();
    h.worker.news.put(News::Changed).ok();
    h.page.hand_in(&mut h.out);
    h.key(Keys::A);
    assert!(h.page.desk.is_none() && h.page.state.last.is_none());
    assert!(!h.out.iter().any(|i| matches!(i, Intent::Work(_) | Intent::Toggle)));
    assert_eq!(h.out.iter().filter(|i| matches!(i, Intent::Rescan)).count(), 1);
}

#[test]
fn a_note_waits_behind_cancel_and_returns_after_the_transfer() {
    let mut h = Hand::new(Phase::Connected);
    h.worker.news.put(News::Note("Pending note".into(), true)).ok();
    h.release();
    assert!(h.has(Note));
    h.worker.cable.state.get().unwrap().phase = Phase::Receiving;
    h.release();
    assert!(h.has(Cancel) && !h.has(Note));
    h.down((80., 175.));
    h.worker.news.put(News::Note("Later note".into(), true)).ok();
    h.worker.news.put(News::Play(1, 15, 3, 1_000, 80_000, 0)).ok();
    h.release();
    assert!(h.worker.cable.cancel.load(Acquire));
    assert!(h.page.note.is_some() && !h.has(Cancel));
    h.worker.cable.state.get().unwrap().phase = Phase::Connected;
    h.release();
    assert!(h.has(Note));
    h.down((229., 175.));
    h.release();
    assert!(h.page.note.is_none() && h.page.desk.is_some());
    assert!(!h.worker.cable.stop.load(Acquire));
}

#[test]
fn sixty_remote_round_trips_leave_the_connection_alone() {
    let mut h = Hand::new(Phase::Connected);
    for _ in 0..60 {
        h.down((77., 173.));
        h.release();
        assert!(h.page.remote);
        h.key(Keys::B);
        assert!(!h.page.remote && h.page.desk.is_some() && !h.page.back());
    }
    assert!(h.worker.keys.take().is_none() && !h.worker.cable.stop.load(Acquire));
}

#[test]
fn remote_before_sharing_and_output_feedback() {
    let mut h = Hand::new(Phase::Connected);
    h.key(Keys::X);
    for (x, y) in [(53., 127.), (160., 127.), (255., 127.), (159., 84.)] {
        h.down((x, y));
        h.release();
    }
    h.key(Keys::A);
    h.key(Keys::UP);
    assert!(h.worker.keys.take().is_none());
    h.worker.news.put(News::Play(3, 14, 7, 0, 0, 31)).ok();
    h.release();
    assert!(h.page.enabled(Play) && h.page.enabled(Mute) && !h.page.enabled(Seek));
    for pt in [(55., 82.), (159., 82.), (254., 82.), (55., 126.), (159., 126.), (254., 126.)] {
        h.down(pt);
        h.release();
    }
    assert!(matches!(h.worker.keys.take(), Some(Key::Previous)));
    assert!(matches!(h.worker.keys.take(), Some(Key::Play)));
    assert!(matches!(h.worker.keys.take(), Some(Key::Next)));
    assert!(matches!(h.worker.keys.take(), Some(Key::Volume(-1))));
    assert!(matches!(h.worker.keys.take(), Some(Key::Mute)));
    assert!(matches!(h.worker.keys.take(), Some(Key::Volume(1))));
    assert!(h.worker.keys.take().is_none());
    h.worker.news.put(News::Play(1, 15, 7, 1000, 20000, 159)).ok();
    h.release();
    assert_eq!(h.page.air.output, 159);
    assert!(h.page.enabled(Seek));
    h.down((159., 82.));
    h.release();
    assert!(matches!(h.worker.keys.take(), Some(Key::Pause)));
    h.worker.news.put(News::Play(2, 8, 8, 0, 0, 127)).ok();
    h.release();
    assert!(!h.page.enabled(Mute) && h.page.enabled(Play));
    h.worker.news.put(News::Bye).ok();
    h.release();
    assert!(!h.page.enabled(Mute) && !h.page.enabled(Play));
}

#[test]
fn only_available_controls_can_affect_the_current_song() {
    let mut h = Hand::new(Phase::Connected);
    h.key(Keys::X);
    for at in [(63., 80.), (158., 80.), (257., 80.), (120., 38.), (234., 173.)] {
        h.down(at);
        h.release();
    }
    h.key(Keys::RIGHT);
    h.key(Keys::Y);
    assert!(!h.page.air.full && h.worker.keys.take().is_none());
    h.worker.news.put(News::Play(1, 15, 1, 9_990, 10_000, 0)).ok();
    h.release();
    h.key(Keys::RIGHT);
    assert!(matches!(h.worker.keys.take(), Some(Key::Seek(10_000))));
    h.down((158., 80.));
    h.worker.news.put(News::Song(2, "Other".into(), "Group".into(), "Album".into())).ok();
    h.release();
    assert!(h.worker.keys.take().is_none());
    assert_eq!((h.page.air.can, h.page.air.len, h.page.second), (0, 0, 0));
    h.worker.news.put(News::Play(2, 8, 2, 20_000, 100_000, 0)).ok();
    h.release();
    h.down((158., 80.));
    h.release();
    assert!(matches!(h.worker.keys.take(), Some(Key::Play)));
    assert!(h.worker.keys.take().is_none());
    h.key(Keys::B);
    assert!(!h.page.remote && h.page.desk.is_some());
}

#[test]
fn dragging_away_even_after_half_a_second_cancels_a_press() {
    let mut h = Hand::new(Phase::Connected);
    for _ in 0..45 {
        h.frame(Keys(0), Some((230., 174.)));
    }
    assert!(h.page.desk.is_some());
    h.down((50., 173.));
    h.release();
    assert!(h.page.desk.is_some() && !h.page.remote);
    assert!(!h.worker.cable.stop.load(Acquire));
    h.down((230., 174.));
    h.release();
    assert!(h.page.desk.is_none());
}

#[test]
fn every_setup_step_fits_the_slip_without_shortening() {
    extern crate std;
    use ft_draw::Font;
    let demo = Demo::default();
    let m = Moment { model: &demo, dt: 0., time: 0., tilt: (0., 0.), depth: 0. };
    let mut t = crate::hands::letters(&[Font::Body, Font::Title]);
    let mut l = List::default();
    let mut p = kit::Pen::new(&m, &mut l, &mut t);
    for w in [&ft_view::words::KOREAN, &ft_view::words::ENGLISH] {
        p.words = w;
        for after in [false, true] {
            for s in paint::setup_steps(&p, after) {
                for f in [Font::Body, Font::Title] {
                    assert!(p.t.width(f, s) <= 142, "{s}");
                }
            }
        }
    }
}
#[test]
fn each_console_has_its_picture_and_only_that_is_loaded() {
    let mut names = Vec::new();
    for model in 0..=6 {
        let mut p = Page::default();
        let mut demo = Demo::new();
        demo.status.model = model;
        let m = Moment { model: &demo, dt: 0., time: 0., tilt: (0., 0.), depth: 0. };
        assert_eq!(p.also(), ALSO);
        assert!(p.step(&m, &Input::default(), &mut Vec::new()));
        assert_eq!(p.also(), [ALSO, &[pocket(model)]].concat());
        names.push(art::name(pocket(model)).unwrap());
    }
    assert_eq!(names, ["ctr", "spr", "n3ds", "ftr", "red", "jan", "jan"].map(|n| alloc::format!("pocket_{n}")));
}
#[test]
fn every_console_has_room_beside_the_netbook() {
    for (i, console) in paint::POCKETS.iter().enumerate() {
        assert_eq!(console.tex.0 >> 8, pocket(i as u8) + 1, "{i}");
        let (x, y) = paint::place(console);
        let (w, h) = console.size();
        // the lid of the netbook ends at 274, the feet of the router at 60; the last points of a picture are its shade
        assert!(x >= 274. && x + w <= 402. && y >= 60. && y + h <= 230., "{i}: {x} {y} {w} {h}");
    }
}
#[test]
fn the_keys_at_the_lower_edge_keep_their_places() {
    let ended = [Stop::Ready, Stop::Card, Stop::Damaged, Stop::Waiting, Stop::End(End::Unpaired), Stop::End(End::Lid)];
    let phases = [Phase::Discovery, Phase::Connecting, Phase::Connected, Phase::Receiving, Phase::Sending];
    let states = ended
        .map(|stop| State { phase: Phase::Ended, stop, ..State::default() })
        .into_iter()
        .chain(phases.map(|phase| State { phase, ..State::default() }));
    for s in states {
        for (address, remote) in [(false, false), (true, false), (false, true)] {
            for (b, r) in buttons(&s, address, remote, true, false).iter().filter(|(_, r)| r.y > 150.) {
                assert!(KEYS.contains(r), "{b:?} {r:?}");
            }
        }
    }
    // the remote: one line for each row, and the outer keys as far from the edge on the left as on the right
    let all = buttons(&State { phase: Phase::Connected, ..State::default() }, false, true, false, false);
    let middle = |b: Button| all.iter().find(|x| x.0 == b).unwrap().1.middle();
    assert!(middle(Prev).1 == middle(Play).1 && middle(Next).1 == middle(Play).1);
    assert!(middle(Less).1 == middle(Mute).1 && middle(More).1 == middle(Mute).1);
    assert_eq!((middle(Prev).0, middle(Next).0), (middle(Less).0, middle(More).0));
    assert_eq!(middle(Prev).0 + middle(Next).0, 320.);
}
#[test]
fn words_below_each_other_have_letters_of_one_size() {
    extern crate std;
    use ft_draw::Font;
    let demo = Demo::default();
    let m = Moment { model: &demo, dt: 0., time: 0., tilt: (0., 0.), depth: 0. };
    let mut t = crate::hands::letters(&[Font::Small, Font::Body, Font::Title]);
    let mut l = List::default();
    let mut p = kit::Pen::new(&m, &mut l, &mut t);
    let long = "Verbindung mit dem PC";
    let wide = |p: &kit::Pen, f| p.t.width(f, long) as f32;
    for large in [false, true] {
        p.large = large;
        let (own, body, small) = (p.font(), wide(&p, Font::Body), wide(&p, Font::Small));
        assert!(paint::letters(&p, wide(&p, own), &["PC", long, ""]) == own);
        assert!(paint::letters(&p, body, &["PC", long]) == Font::Body);
        assert!(paint::letters(&p, small, &["PC", long]) == Font::Small);
        assert!(paint::letters(&p, small, &["PC", "SD"]) == own);
    }
}
