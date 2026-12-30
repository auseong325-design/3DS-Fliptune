// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::hands::Hands;
use ft_base::Mem;
use ft_view::toy::Toy;

#[derive(Default)]
struct Page {
    scan: Scanner,
    result: Option<Event>,
}
impl Toy for Page {
    fn group(&self) -> u16 {
        crate::art::PC
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        if self.result.is_some() {
            return false;
        }
        let event = self.scan.step(m, i, out);
        if !matches!(event, Event::Waiting) {
            self.result = Some(event);
        }
        self.scan.dirty()
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.scan.top(m, l, t);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.scan.bottom(m, l, t);
    }
    fn back(&self) -> bool {
        self.result.is_some()
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.scan.close(out);
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.scan.close(out);
    }
}
pub(in crate::pc) fn ticket() -> String {
    format!("FT3:1:192.168.144.218:{}:{}", "1A".repeat(32), "2B".repeat(16))
}
pub(in crate::pc) fn frame(value: &str, large: bool) -> Shot {
    let q = ft_drawer::qr::make_full(value).unwrap();
    let (w, h) = if large { (640, 480) } else { (400, 240) };
    let mut seed = 27u32;
    let mut points: Vec<u8> = (0..w * h)
        .map(|_| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            194 + (seed >> 27) as u8
        })
        .collect();
    let d = if large { 5 } else { 4 };
    let side = q.side * d;
    for y in 0..side {
        for x in 0..side {
            let offset = (y + (h - side) / 2) * w + (w - side) / 2 + x;
            points[offset] = 245 - 230 * q.modules[(y / d) * q.side + x / d];
        }
    }
    if large {
        let left = points.into_iter().map(|b| (u16::from(b) >> 3) * 0x841).collect();
        Shot::Picture { w: 640, h: 480, left, right: None }
    } else {
        Shot::Grey(points)
    }
}
fn shooting() -> (Hands<Page>, Mem) {
    let mut h = Hands::new(Page::default());
    let card = Mem::new();
    h.demo.seeing = Seeing::Yes(1);
    h.wait(&card, 48);
    assert!(h.page.scan.asked && h.page.scan.opened);
    assert!(matches!(&h.wishes[..], [Intent::Eye(Eye::Outer), Intent::Shoot(Shoot::Grey)]));
    (h, card)
}
#[test]
fn one_private_result_from_a_preview_or_a_manually_requested_picture() {
    for large in [true, false] {
        let (mut h, card) = shooting();
        if large {
            h.press(&card, Keys::A);
            // An auto request was already in flight. It must give way to the
            // requested picture without a second simultaneous exposure.
            *h.demo.shot.borrow_mut() = Some(frame("unrelated", false));
            h.wait(&card, 64);
            assert!(matches!(h.wishes.last(), Some(Intent::Shoot(Shoot::Picture))));
        }
        *h.demo.shot.borrow_mut() = Some(frame(&ticket(), large));
        h.wait(&card, 6300);
        let Some(Event::Read(read)) = h.page.result.as_ref() else { panic!("no invitation") };
        assert_eq!(read.ip().octets(), [192, 168, 144, 218]);
        h.page.leave(&mut h.wishes);
        assert_eq!(h.wishes.iter().filter(|i| matches!(i, Intent::Eye(Eye::Off))).count(), 1);
        assert_eq!(h.wishes.iter().filter(|i| matches!(i, Intent::Shoot(_))).count(), 1 + large as usize);
        assert!(card.paths().is_empty());
    }
}
#[test]
fn unrelated_code_then_new_picture() {
    let (mut h, card) = shooting();
    *h.demo.shot.borrow_mut() = Some(frame("https://example.invalid", false));
    h.wait(&card, 4900);
    assert!(h.page.result.is_none() && h.page.scan.status == Status::Wrong);
    assert!(!h.page.scan.asked && h.page.scan.work.is_none());
    h.demo.seeing = Seeing::Yes(2);
    *h.demo.shot.borrow_mut() = Some(frame(&ticket(), false));
    h.wait(&card, 4900);
    assert!(matches!(h.page.result, Some(Event::Read(_))));
    assert!(card.paths().is_empty());
}
#[test]
fn no_restart_from_an_abandoned_job() {
    for leave in [false, true] {
        let (mut h, card) = shooting();
        h.may = (false, false);
        *h.demo.shot.borrow_mut() = Some(frame(&ticket(), false));
        h.wait(&card, 320);
        assert!(h.page.scan.work.is_some());
        if leave {
            h.tap(&card, KEYS[0].middle());
            assert!(matches!(h.page.result, Some(Event::Cancel)));
        } else {
            h.page.hand_in(&mut h.wishes);
            h.demo.seeing = Seeing::Opening;
        }
        assert!(matches!(h.wishes.last(), Some(Intent::Eye(Eye::Off))));
        h.may = (true, true);
        h.wait(&card, 5400);
        assert!(!matches!(h.page.result, Some(Event::Read(_))));
        assert!(h.page.scan.work.is_none());
        assert_eq!(h.wishes.iter().filter(|i| matches!(i, Intent::Eye(Eye::Outer))).count(), if leave { 1 } else { 2 });
    }
}
#[test]
fn missing_or_stalled_camera_can_retry_and_always_go_back() {
    for eye in [Seeing::Failed(-1), Seeing::Opening, Seeing::Yes(7)] {
        let mut h = Hands::new(Page::default());
        let card = Mem::new();
        h.demo.state = ft_view::model::Playing::Paused;
        h.demo.seeing = eye;
        h.wait(&card, 9000);
        assert!(h.page.scan.status == Status::Camera && !h.page.scan.opened);
        let pictures = h.pictures;
        h.wait(&card, 1000);
        assert_eq!(h.pictures, pictures);
        h.demo.seeing = Seeing::Yes(9);
        h.tap(&card, KEYS[1].middle());
        assert!(h.page.scan.asked);
        h.press(&card, Keys::B);
        assert!(matches!(h.page.result, Some(Event::Cancel)));
        assert_eq!(h.wishes.iter().filter(|i| matches!(i, Intent::Eye(Eye::Off))).count(), 2);
    }
}
#[test]
fn a_failed_camera_never_cycles_power_while_retry_is_held() {
    let mut h = Hands::new(Page::default());
    let card = Mem::new();
    h.demo.seeing = Seeing::Failed(-1);
    h.wait(&card, 250);
    for _ in 0..80 {
        h.frame(&card, None, Keys::A);
    }
    h.wait(&card, 200);
    assert!(h.page.scan.status == Status::Camera);
    assert_eq!(h.wishes.iter().filter(|i| matches!(i, Intent::Eye(Eye::Outer))).count(), 2);
    assert_eq!(h.wishes.iter().filter(|i| matches!(i, Intent::Eye(Eye::Off))).count(), 2);
}

#[test]
fn only_a_single_text_symbol_can_be_handed_to_the_link() {
    let mut r = Read::default();
    r.text = ticket();
    assert!(invitation(&r).is_some());
    r.part = Some((0, 2, 3));
    assert!(invitation(&r).is_none());
    r.part = None;
    r.binary = true;
    assert!(invitation(&r).is_none());
    r.binary = false;
    r.text.push_str("12345678901234567890");
    assert!(invitation(&r).is_none());
}

#[test]
fn flip_discards_pending_decoder_and_scans_on_inner() {
    let (mut h, card) = shooting();
    h.may = (false, false);
    *h.demo.shot.borrow_mut() = Some(frame(&ticket(), false));
    h.wait(&card, 190);
    assert!(h.page.scan.work.is_some());
    h.press(&card, Keys::X);
    assert!(h.page.scan.inner && h.page.scan.work.is_none());
    assert!(h.wishes.iter().any(|i| matches!(i, Intent::Eye(Eye::Inner))));
    h.may = (true, true);
    h.wait(&card, 200);
    assert!(h.page.result.is_none());
    *h.demo.shot.borrow_mut() = Some(frame(&ticket(), false));
    h.wait(&card, 4800);
    assert!(matches!(h.page.result, Some(Event::Read(_))));
    assert!(card.paths().is_empty());
}

#[test]
fn flip_reaches_the_other_sensor_even_when_the_first_is_broken() {
    let mut h = Hands::new(Page::default());
    let card = Mem::new();
    h.demo.seeing = Seeing::Failed(-1);
    h.wait(&card, 310);
    h.tap(&card, FLIP.middle());
    assert!(h.page.scan.inner && h.page.scan.status.stopped());
    h.demo.seeing = Seeing::Yes(1);
    h.press(&card, Keys::A);
    assert!(h.page.scan.inner && h.page.scan.asked);
    h.tap(&card, FLIP.middle());
    assert!(!h.page.scan.inner && h.page.scan.asked);
    h.press(&card, Keys::B);
    assert!(matches!(h.page.result, Some(Event::Cancel)));
}
