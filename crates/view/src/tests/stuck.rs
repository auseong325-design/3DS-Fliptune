// SPDX-License-Identifier: MIT
//! The sticky notes of the song that plays: when they come, how long they stay, how the hand calls them.
use super::*;
use crate::{model::Playing, stuck::TOUCH, toy::STICKY};
use ft_drawer::sticky::{Look, Slip, Slips, SHOWN};

fn noted(notes: &[Option<u32>], song: u64) -> Slips {
    let one = |(i, &at): (usize, &Option<u32>)| Slip {
        path: format!("/{i}"),
        at,
        color: i as u8,
        look: if i % 2 == 0 {
            Look::Words("비 오는 날\n창밖 보기".into())
        } else {
            Look::Dots(vec![0x8000; SHOWN.0 * SHOWN.1])
        },
        fresh: false,
    };
    Slips { list: notes.iter().enumerate().map(one).collect(), song, stamp: song as u32 }
}
fn playing(notes: &[Option<u32>]) -> Rig {
    let mut r = rig();
    (r.demo.ms, r.demo.state) = (0, Playing::Yes);
    r.demo.slips = Some(noted(notes, 1));
    r
}
/// The one that is open
fn open(r: &Rig) -> Option<usize> {
    let s = &r.view.screens.stuck;
    s.seen(&r.demo).map(|_| s.shown)
}
#[test]
fn a_note_comes_at_its_moment_and_folds_itself_up() {
    let mut r = playing(&[None, Some(20_000)]);
    r.wait(100);
    assert_eq!(open(&r), Some(0), "one on the whole song comes with its beginning");
    r.wait(5_600);
    assert_eq!(open(&r), Some(0));
    r.wait(400);
    assert_eq!(open(&r), None);
    r.wait(13_700);
    assert_eq!(open(&r), None);
    // whoever is on another page misses it
    r.wait(400);
    assert_eq!(open(&r), Some(1));
    r.wait(6_500);
    assert_eq!(open(&r), None);
    // gone back in the song by hand: it has its moment again, but nothing that is only passed over comes
    r.demo.ms = 19_500;
    r.wait(700);
    assert_eq!(open(&r), Some(1));
    r.wait(6_500);
    r.demo.ms = 10_000;
    r.wait(100);
    r.demo.ms = 30_000;
    r.wait(100);
    assert_eq!(open(&r), None);
    // another song without any
    r.demo.slips = None;
    r.demo.ms = 0;
    r.wait(500);
    assert_eq!(open(&r), None);
}
#[test]
fn two_at_once_follow_each_other() {
    let mut r = playing(&[Some(1_000), Some(1_200), Some(1_300)]);
    r.wait(1_500);
    assert_eq!(open(&r), Some(0));
    r.wait(3_600);
    assert_eq!(open(&r), Some(1));
    r.wait(3_600);
    assert_eq!(open(&r), Some(2));
    r.wait(5_000);
    assert_eq!(open(&r), Some(2), "the last one has its whole time");
    r.wait(1_800);
    assert_eq!(open(&r), None);
}
#[test]
fn the_corner_unfolds_all_of_them_and_they_stay() {
    let mut r = playing(&[Some(90_000), Some(100_000)]);
    r.demo.state = Playing::Paused;
    r.wait(200);
    r.tap_on(TOUCH);
    assert_eq!(open(&r), Some(0));
    r.wait(20_000);
    assert_eq!(open(&r), Some(0), "what the hand unfolds stays");
    r.drawn = (0, 0);
    r.demo.status.date.sec = 0;
    assert_eq!(r.idle(20_000), (0, 0), "and is not drawn again");
    r.tap_on(TOUCH);
    r.wait(800);
    assert_eq!(open(&r), Some(1));
    r.tap_on(TOUCH);
    r.wait(800);
    assert_eq!(open(&r), None);
    r.tap_on(TOUCH);
    assert!(open(&r).is_some());
}
#[test]
fn one_that_comes_after_the_hand_folds_itself_up() {
    let mut r = playing(&[None, Some(20_000)]);
    r.wait(8_000);
    r.tap_on(TOUCH);
    assert_eq!(open(&r), Some(0));
    r.wait(11_000);
    assert_eq!(open(&r), Some(0), "by hand");
    r.wait(2_500);
    assert_eq!(open(&r), Some(1), "its moment");
    r.wait(6_500);
    assert_eq!(open(&r), None);
}
#[test]
fn as_the_owner_wants_it() {
    let mut r = playing(&[None]);
    r.demo.settings[Setting::Notes as usize] = 1;
    r.wait(500);
    assert_eq!(open(&r), None, "only the corner");
    r.tap_on(TOUCH);
    assert_eq!(open(&r), Some(0));
    r.demo.settings[Setting::Notes as usize] = 2;
    r.wait(100);
    assert_eq!(open(&r), None);
    r.tap_on(TOUCH);
    assert_eq!(open(&r), None, "there is nothing to touch");
    // where nothing moves by itself it is there and gone at once
    let mut r = playing(&[None]);
    r.demo.settings[Setting::Motion as usize] = 0;
    r.wait(64);
    assert_eq!(open(&r), Some(0));
    r.wait(6_100);
    assert_eq!(open(&r), None);
}
#[test]
fn a_new_one_shows_itself() {
    let mut r = playing(&[Some(90_000)]);
    r.wait(12_000);
    let mut s = noted(&[Some(90_000), None], 1);
    (s.stamp, s.list[1].fresh) = (2, true);
    r.demo.slips = Some(s);
    r.wait(200);
    assert_eq!(open(&r), Some(1));
    // one was thrown away while it lay open
    let mut s = noted(&[Some(90_000)], 1);
    s.stamp = 3;
    r.demo.slips = Some(s);
    r.wait(8_000);
    assert_eq!((open(&r), r.view.screens.stuck.shown), (None, 0));
}
#[test]
fn the_menu_opens_the_page() {
    assert_eq!(STICKY, 33);
    let mut r = playing(&[None]);
    r.press(Keys::X);
    r.wait(300);
    let s = r.view.screens.sheet.as_ref().unwrap();
    let line = &s.choices[crate::sheets::NOTE as usize];
    assert_eq!((line.name, &*line.value, line.off), (KOREAN.note, "1", false));
}
