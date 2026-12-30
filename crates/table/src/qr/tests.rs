// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::hands::{Hands, TODAY};
use alloc::vec;
use ft_base::{Files, Mem, Mortal};
use ft_drawer::qr::make_full;

fn picture(s: &str) -> Vec<u8> {
    let q = make_full(s).unwrap();
    let mut p = vec![240; 400 * 240];
    let d = 240 / (q.side + 8);
    for y in 0..q.side * d {
        for x in 0..q.side * d {
            p[(y + d * 4) * 400 + x + d * 4 + 80] = 240 - 220 * q.modules[(y / d) * q.side + x / d];
        }
    }
    p
}
fn see(h: &mut Hands<Till>, card: &Mem, s: &str) {
    h.demo.seeing = Seeing::Yes(7);
    *h.demo.shot.borrow_mut() = Some(Shot::Grey(picture(s)));
    h.wait(card, 3000);
    assert!(h.page.mode == Mode::Paper)
}
#[test]
fn pc_invitations_never_become_receipts_or_returned_text() {
    let card = Mem::new();
    for source in [false, true] {
        let mut h = Hands::new(Till::default());
        let text = "FT3:1:192.168.1.5:example-only:never-forward";
        if source {
            h.page.given(Given::Text(text.into()));
        } else {
            h.page.given(Given::Choose);
            h.demo.seeing = Seeing::Yes(7);
            *h.demo.shot.borrow_mut() = Some(Shot::Grey(picture(text)));
        }
        h.wait(&card, 4700);
        assert!(h.page.mode == Mode::Router);
        assert!(h.page.ticket.is_none() && h.page.maker.is_none() && h.page.codes.is_empty());
        assert_eq!(h.page.buttons(), &[Key::Done]);
        assert_eq!(h.page.answer(), Given::Nothing);
        assert!(card.paths().is_empty());
        h.press(&card, Keys::B);
        assert_eq!(h.page.back(), source);
    }
    assert!(for_router("\u{feff}  ft3:2:x"));
    assert!(!for_router("FT3 notes"));
}
#[test]
fn password_stays_off_the_clipboard_card_and_code() {
    let mut h = Hands::new(Till::default());
    let card = Mem::new();
    see(&mut h, &card, r"WIFI:T:WPA;S:the\;field;P:keep\;private;;");
    assert!(card.paths().is_empty());
    assert!(!h.page.reveal);
    assert_eq!(h.page.ticket.as_ref().unwrap().password, "keep;private");
    h.frame(&card, None, Keys::X);
    assert!(h.page.reveal);
    h.frame(&card, None, Keys(0));
    assert!(!h.page.reveal);
    h.tap(&card, (205., 125.));
    assert_eq!(copied(), "the;field\nWPA");
    h.tap(&card, (114., 125.));
    assert!(h.page.sheet.is_some());
    assert!(card.paths().is_empty());
    h.press(&card, Keys::A);
    h.wait(&card, 320);
    assert!(h.page.status == Status::Saved);
    for path in card.paths() {
        let v = card.read(&path, 1000000).unwrap();
        assert!(!v.windows(7).any(|w| w == b"private"))
    }
    h.tap(&card, (115., 153.));
    assert!(h.page.mode == Mode::Code);
    assert_eq!(h.page.ticket.as_ref().unwrap().text, copied());
    let mut u = vec![];
    h.page.uploads(&mut u);
    assert_eq!(u.len(), 2);
    h.page.leave(&mut vec![]);
    h.page.uploads(&mut u);
    assert!(matches!(u.last().unwrap().what, Fill::Drop));
    assert!(h.page.ticket.is_none())
}
#[test]
fn camera_changes_cancellation_and_handoff() {
    let mut h = Hands::new(Till::default());
    let card = Mem::new();
    h.page.given(Given::Choose);
    h.demo.seeing = Seeing::Yes(1);
    *h.demo.shot.borrow_mut() = Some(Shot::Grey(picture("old")));
    h.wait(&card, 150);
    h.press(&card, Keys::X);
    see(&mut h, &card, "책 반납\n버스표");
    assert_eq!(h.page.ticket.as_ref().unwrap().text, "책 반납\n버스표");
    h.tap(&card, (204., 155.));
    assert!(h.page.back());
    h.page.leave(&mut vec![]);
    assert_eq!(h.page.answer(), Given::Text("책 반납\n버스표".into()));
    assert_eq!(h.page.answer(), Given::Nothing)
}
#[test]
fn quiet_and_trembling() {
    let mut h = Hands::new(Till::default());
    let card = Mem::new();
    h.demo.seeing = Seeing::Failed(-7);
    h.demo.state = ft_view::model::Playing::Paused;
    h.wait(&card, 4000);
    let before = h.pictures;
    h.wait(&card, 3200);
    assert_eq!(before, h.pictures);
    for _ in 0..11 {
        for x in [204., 202., 206., 204.] {
            h.frame(&card, Some((x, 123.)), Keys(0))
        }
        h.wait(&card, 128)
    }
    assert_eq!(h.wishes.iter().filter(|w| matches!(w, Intent::Eye(Eye::Inner))).count(), 6);
    assert!(h.page.inside)
}
#[test]
fn interrupted_notes() {
    for cut in 0..2048 {
        let card = Mortal::new(Mem::new(), cut);
        let ok = save_note(&card, TODAY, "three lines\n두 줄\n3").is_ok();
        let dead = card.dead();
        let card = card.card;
        let _ = store::create(&card, TODAY, "txt");
        let notes = store::list(&card, "2026-12").unwrap();
        assert!(notes.len() <= 1);
        if let Some(n) = notes.first() {
            assert_eq!(card.read(&n.path(), 100).unwrap(), "three lines\n두 줄\n3".as_bytes())
        }
        if !dead {
            assert!(ok);
            assert_eq!(notes.len(), 1);
            return;
        }
    }
    panic!("unbounded write")
}
#[test]
fn ten_thousand_touches() {
    let mut h = Hands::new(Till::default());
    let card = Mem::new();
    let mut seed = 4121u32;
    let mut next = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed >> 12
    };
    for j in 0..10000 {
        if h.page.back() {
            h.page.leave(&mut vec![]);
            h.page = Till::default()
        }
        if j % 181 == 0 {
            h.page.given(Given::Text("밤하늘".into()))
        }
        let at = ((next() % 320) as f32, (next() % 208) as f32);
        let k = if j % 11 == 0 { Keys(1 << (next() % 8)) } else { Keys(0) };
        h.frame(&card, Some(at), k);
        h.frame(&card, None, Keys(0));
        h.frame(&card, None, Keys(0));
    }
    assert!(h.pictures > 5000)
}
#[test]
fn card_image_and_return() {
    let mut h = Hands::new(Till::default());
    let card = Mem::new();
    card.put("/paper.png", include_bytes!("../../examples/fixtures/qr.png").to_vec());
    h.page.given(Given::File("/paper.png".into()));
    h.wait(&card, 12000);
    assert_eq!(h.page.ticket.as_ref().unwrap().text, "QR032");
    h.press(&card, Keys::B);
    h.page.given(Given::File("/absent.png".into()));
    h.wait(&card, 400);
    assert!(h.page.status == Status::Missing);
    h.press(&card, Keys::B);
    for _ in 0..60 {
        h.press(&card, Keys::X);
        h.wait(&card, 112);
    }
    assert!(!h.page.inside);
    assert_eq!(h.wishes.iter().filter(|w| matches!(w, Intent::Eye(Eye::Inner))).count(), 30)
}
#[test]
fn separate_messages_and_duplicates() {
    let mut p = Parts::default();
    let part = |i, parity, text: &str| Read { part: Some((i, 2, parity)), text: text.into(), ..Read::default() };
    assert!(p.add(part(1, 7, "wrong")).is_none());
    assert!(p.add(part(1, 8, "two")).is_none());
    assert!(p.add(part(1, 8, "two")).is_none());
    assert_eq!(p.add(part(0, 8, "one ")).unwrap().text, "one two");
    assert_eq!(p.count(), (0, 0))
}
#[test]
fn password_can_only_be_saved_by_explicit_choice() {
    let mut h = Hands::new(Till::default());
    let card = Mem::new();
    see(&mut h, &card, "WIFI:T:WPA;S:corner;P:my-test-value;;");
    h.tap(&card, (114., 126.));
    h.press(&card, Keys::DOWN);
    assert!(card.paths().is_empty());
    h.press(&card, Keys::A);
    h.wait(&card, 320);
    let notes = store::list(&card, "2026-12").unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(card.read(&notes[0].path(), 128).unwrap(), b"corner\nWPA\nmy-test-value");
}
#[test]
fn still_in_view_after_back() {
    let mut h = Hands::new(Till::default());
    let card = Mem::new();
    see(&mut h, &card, "window");
    h.press(&card, Keys::B);
    h.demo.seeing = Seeing::Yes(9);
    h.wishes.clear();
    h.wait(&card, 600);
    assert!(!h.wishes.iter().any(|i| matches!(i, Intent::Shoot(_))));
    h.press(&card, Keys::A);
    assert!(h.wishes.iter().any(|i| matches!(i, Intent::Shoot(Shoot::Picture))));
    h.press(&card, Keys::Y);
    assert!(h.page.sheet.is_some())
}

#[test]
fn touch_back_from_a_made_code_leaves_time_to_move_the_camera() {
    let mut h = Hands::new(Till::default());
    let card = Mem::new();
    h.press(&card, Keys::Y);
    h.press(&card, Keys::DOWN);
    h.press(&card, Keys::A);
    h.wait(&card, 640);
    assert!(h.page.mode == Mode::Code);
    h.demo.seeing = Seeing::Yes(31);
    h.wishes.clear();
    h.tap(&card, BACK[1].middle());
    h.wait(&card, 640);
    assert!(h.page.mode == Mode::Live);
    assert!(!h.wishes.iter().any(|i| matches!(i, Intent::Shoot(_))));
    h.wait(&card, 900);
    assert!(h.wishes.iter().any(|i| matches!(i, Intent::Shoot(Shoot::Grey))));
}

#[test]
fn a_code_requested_by_another_page_returns_without_opening_the_camera() {
    let card = Mem::new();
    for pen in [true, false] {
        let mut h = Hands::new(Till::default());
        h.page.given(Given::Text("미술 시간\nPaper stars".into()));
        h.wait(&card, 480);
        assert!(h.page.mode == Mode::Code && h.page.side > 0);
        if pen {
            h.tap(&card, BACK[1].middle());
        } else {
            h.press(&card, Keys::B);
        }
        assert!(h.page.back());
        assert!(!h.wishes.iter().any(|i| matches!(i, Intent::Eye(_))));
        assert!(h.page.ticket.is_none() && h.page.maker.is_none() && h.page.side == 0);
    }
}

#[test]
fn an_empty_external_note_never_starts_a_live_scan() {
    let card = Mem::new();
    let mut h = Hands::new(Till::default());
    h.page.given(Given::Text(String::new()));
    h.wait(&card, 500);
    assert!(h.page.status == Status::Empty);
    assert!(!h.wishes.iter().any(|i| matches!(i, Intent::Eye(_))));
    h.press(&card, Keys::B);
    assert!(h.page.gone);
}

#[test]
fn saving_a_note_only_once_survives_preview_and_back() {
    let card = Mem::new();
    let mut h = Hands::new(Till::default());
    see(&mut h, &card, "복숭아\n우유");
    h.tap(&card, KEYS[0].middle());
    h.tap(&card, KEYS[2].middle());
    h.tap(&card, BACK[1].middle());
    assert!(h.page.mode == Mode::Paper);
    h.tap(&card, KEYS[0].middle());
    assert_eq!(store::list(&card, "2026-12").unwrap().len(), 1);
}

#[test]
fn a_flick_on_the_printer_scrolls_once_even_when_the_pen_has_stopped() {
    let card = Mem::new();
    let mut h = Hands::new(Till::default());
    see(&mut h, &card, "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\nm\nn\no\np");
    for y in [79., 77., 81., 79.] {
        h.frame(&card, Some((161., y)), Keys(0));
    }
    assert_eq!(h.page.scroll, 0);
    for y in [75., 72., 66., 60.] {
        h.frame(&card, Some((161., y)), Keys(0));
    }
    for _ in 0..36 {
        h.frame(&card, Some((161., 60.)), Keys(0));
    }
    assert_eq!(h.page.scroll, 1);
    h.wait(&card, 48);
    h.tap(&card, KEYS[2].middle());
    h.press(&card, Keys::B);
    assert_eq!(h.page.scroll, 1);
}

#[test]
fn a_missing_photo_can_be_replaced_without_reopening_the_camera() {
    let card = Mem::new();
    let mut h = Hands::new(Till::default());
    h.page.given(Given::File("/absent.png".into()));
    h.wait(&card, 400);
    assert!(h.page.status == Status::Missing);
    h.tap(&card, KEYS[0].middle());
    assert_eq!(h.page.wants(), Some(Want::Picture));
    assert_eq!(h.page.wants(), None);
    h.page.given(Given::Nothing);
    h.wait(&card, 100);
    assert!(h.page.mode == Mode::Photo);
    card.put("/paper.png", include_bytes!("../../examples/fixtures/qr.png").to_vec());
    h.press(&card, Keys::A);
    assert_eq!(h.page.wants(), Some(Want::Picture));
    h.page.given(Given::File("/paper.png".into()));
    h.wait(&card, 12000);
    assert_eq!(h.page.ticket.as_ref().unwrap().text, "QR032");
    assert!(!h.wishes.iter().any(|i| matches!(i, Intent::Eye(_))));
}

#[test]
fn editing_an_empty_note_and_returning_from_a_preview() {
    let card = Mem::new();
    for left in [false, true] {
        let mut h = Hands::new(Till::default());
        h.demo.settings[Setting::LeftHand as usize] = left as i32;
        h.press(&card, Keys::Y);
        h.press(&card, if left { Keys::RIGHT } else { Keys::A });
        h.wait(&card, 400);
        assert!(h.page.mode == Mode::Edit && h.page.disabled(Key::Code) && h.page.disabled(Key::Undo));
        h.tap(&card, EDIT[2].middle());
        h.press(&card, Keys::A);
        assert!(h.page.mode == Mode::Edit && h.page.maker.is_none());
        h.tap(&card, (22., 75.));
        let typed = String::from(h.page.draft.as_ref().unwrap().editor.text());
        assert!(!typed.is_empty());
        assert!(!h.page.disabled(Key::Undo));
        h.tap(&card, EDIT[2].middle());
        assert!(h.page.mode == Mode::Code);
        h.tap(&card, BACK[1].middle());
        assert!(h.page.mode == Mode::Edit);
        assert_eq!(h.page.draft.as_ref().unwrap().editor.text(), typed);
        h.press(&card, Keys::Y);
        assert!(h.page.disabled(Key::Code));
    }
}

#[test]
fn a_late_write_must_not_mark_the_next_receipt_as_saved() {
    let card = Mem::new();
    let mut h = Hands::new(Till::default());
    see(&mut h, &card, "first note");
    h.may.1 = false;
    h.tap(&card, KEYS[0].middle());
    assert!(h.page.unsaved());
    h.press(&card, Keys::B);
    h.wait(&card, 1500);
    see(&mut h, &card, "next note");
    assert!(h.page.disabled(Key::Note));
    h.may.1 = true;
    h.wait(&card, 400);
    assert!(!h.page.saved && !h.page.disabled(Key::Note));
    assert!(h.page.status == Status::Ready);
    h.tap(&card, KEYS[0].middle());
    assert!(h.page.saved);
    let mut items: Vec<_> =
        store::list(&card, "2026-12").unwrap().iter().map(|item| card.read(&item.path(), 40).unwrap()).collect();
    items.sort();
    assert_eq!(items, [b"first note".to_vec(), b"next note".to_vec()]);
}

#[test]
fn back_or_a_new_choice_cancels_a_delayed_to_do_request() {
    let card = Mem::new();
    for key in [Keys::B, Keys::X, Keys::Y] {
        let mut h = Hands::new(Till::default());
        h.may.0 = false;
        h.press(&card, Keys::Y);
        h.press(&card, Keys::DOWN);
        h.press(&card, Keys::DOWN);
        h.press(&card, Keys::A);
        h.wait(&card, 500);
        assert!(h.page.load.is_some());
        h.press(&card, key);
        h.may.0 = true;
        h.wait(&card, 500);
        assert!(!h.page.gone && h.page.load.is_none() && h.page.mode == Mode::Live);
        assert_eq!(h.page.sheet.is_some(), key == Keys::Y);
        assert_eq!(h.page.inside, key == Keys::X);
    }
}

fn frame_of(h: &mut Hands<Till>, card: &Mem, number: u32, pixels: Vec<u8>) {
    h.demo.seeing = Seeing::Yes(number);
    *h.demo.shot.borrow_mut() = Some(Shot::Grey(pixels));
    h.wait(card, 3200);
}

#[test]
fn a_code_left_under_the_lens_does_not_print_again_after_the_grace_period() {
    let card = Mem::new();
    let mut h = Hands::new(Till::default());
    see(&mut h, &card, "window");
    h.press(&card, Keys::B);
    h.wait(&card, 1800);
    for n in 8..=9 {
        frame_of(&mut h, &card, n, picture("window"));
        assert!(h.page.mode == Mode::Live && h.page.ticket.is_none());
    }
    frame_of(&mut h, &card, 10, picture("second"));
    assert_eq!(h.page.ticket.as_ref().unwrap().text, "second");
    h.press(&card, Keys::B);
    h.wait(&card, 1600);
    for n in 11..=12 {
        frame_of(&mut h, &card, n, vec![230; 400 * 240]);
    }
    frame_of(&mut h, &card, 13, picture("second"));
    assert_eq!(h.page.ticket.as_ref().unwrap().text, "second");
}

#[test]
fn read_now_can_repeat_the_last_scan() {
    let card = Mem::new();
    let mut h = Hands::new(Till::default());
    see(&mut h, &card, "한 번 더");
    h.press(&card, Keys::B);
    h.press(&card, Keys::A);
    let left = picture("한 번 더").iter().map(|&y| if y < 128 { 0 } else { 65535 }).collect();
    *h.demo.shot.borrow_mut() = Some(Shot::Picture { w: 400, h: 240, left, right: None });
    h.wait(&card, 5000);
    assert_eq!(h.page.ticket.as_ref().unwrap().text, "한 번 더");
}

#[test]
fn a_photo_interrupted_by_hand_in_resumes_or_can_be_cancelled() {
    let card = Mem::new();
    card.put("/paper.png", include_bytes!("../../examples/fixtures/qr.png").to_vec());
    for cancel in [false, true] {
        let mut h = Hands::new(Till::default());
        h.may.0 = false;
        h.page.given(Given::File("/paper.png".into()));
        h.wait(&card, 128);
        assert!(h.page.scan.is_some());
        h.page.hand_in(&mut vec![]);
        if cancel {
            h.press(&card, Keys::B);
        }
        h.may.0 = true;
        h.wait(&card, 12000);
        if cancel {
            assert!(h.page.mode == Mode::Live && h.page.ticket.is_none());
        } else {
            assert!(h.page.mode == Mode::Paper);
            assert_eq!(h.page.ticket.as_ref().unwrap().text, "QR032");
        }
    }
}
