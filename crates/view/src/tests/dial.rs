//! Choosing by letter and digit, as on a jukebox
use super::*;
use crate::{model::Row, skin::Way};

fn box_of(demo: Demo) -> Rig {
    let mut r = Rig::new(demo);
    r.view = View::with(fonts(), |_| Box::new(Plain::with(Way::Jukebox))).unwrap();
    r.wait(400);
    r.shelf(1);
    r.wishes();
    r
}
fn row(r: &Rig, i: u32) -> Row<'_> {
    r.demo.row(Shelf::Songs, i).unwrap()
}
fn touch_number(r: &mut Rig, name: &str) {
    // a list on its way is only stopped by a finger
    r.wait(1500);
    let at = r.place("number", name);
    r.tap(at.x + 10.0, at.y + 12.0);
}
#[test]
fn a_letter_then_a_digit() {
    let mut r = box_of(Demo::large(600));
    r.view.screens.list.open_at(0);
    r.wait(400);
    assert!(r.chosen("number") == "A1" && r.names("number").contains(&"A5".into()));
    // the name of a row still plays it, its number does not
    touch_number(&mut r, "A2");
    assert_eq!(r.wishes(), []);
    assert_eq!(r.names("key").concat(), "ABCDEFGHIJK");
    assert!(r.names("row").is_empty() && r.names("letter").is_empty());
    assert_eq!(r.names("head"), ["A1–K9"]);
    r.tap_name("key", "D");
    assert_eq!(r.names("key").concat(), "123456789");
    assert_eq!(r.names("head"), ["D1–D9"]);
    // back takes the letter away, once more the keys
    r.press(Keys::B);
    assert_eq!(r.names("key").len(), 11);
    r.press(Keys::B);
    assert_eq!((r.names("key").len(), r.view.screens.page), (0, Page::Shelf));
    // D3 is the thirtieth, and it is chosen, seen, and not played
    touch_number(&mut r, "A1");
    r.tap_name("key", "D");
    r.tap_name("key", "3");
    let name = row(&r, 29).name.to_string();
    assert_eq!((r.view.screens.list.chosen, r.chosen("row"), r.chosen("number")), (29, name, "D3".into()));
    assert_eq!(r.wishes(), []);
    r.press(Keys::A);
    assert_eq!(r.wishes(), [Intent::Play(Shelf::Songs, 29)]);
    r.demo.state = Playing::Paused;
    r.wait(300);
    r.demo.status.date.sec = 0;
    assert_eq!(r.idle(20_000), (0, 0));
    // a finger that begins on a number pushes the list all the same
    let at = r.place("number", "D3").middle();
    r.drag(at, (at.0, at.1 - 60.0), 200);
    r.wait(1000);
    assert!(r.names("key").is_empty() && r.view.screens.list.first() > 27);
}
#[test]
fn the_group_of_the_row_that_was_touched() {
    let mut r = box_of(Demo::large(600));
    r.view.screens.list.open_at(250);
    r.wait(400);
    // 250 = 2 * 99 + 52
    assert_eq!(r.chosen("number"), "F8");
    touch_number(&mut r, "F8");
    r.tap_name("key", "A");
    r.tap_name("key", "1");
    assert_eq!(r.view.screens.list.chosen, 198);
    // to the side are the others, as far as there are some
    touch_number(&mut r, "A1");
    r.tap_name("key", "C");
    r.press(Keys::LEFT);
    r.press(Keys::LEFT);
    r.press(Keys::LEFT);
    r.tap_name("key", "A");
    r.tap_name("key", "2");
    assert_eq!(r.view.screens.list.chosen, 1);
    // the last group is not full: what is not there cannot be pressed
    touch_number(&mut r, "A2");
    (0..9).for_each(|_| r.press(Keys::RIGHT));
    let off: Vec<_> = r.seen("key").into_iter().filter(|k| k.2.off).map(|k| k.0).collect();
    assert_eq!(off.concat(), "BCDEFGHIJK".split_at(600 - 6 * 99 - 6).1);
    r.tap_name("key", "K");
    assert_eq!(r.names("key").len(), 11);
    r.tap_name("key", "A");
    r.tap_name("key", "7");
    assert_eq!(r.names("key").len(), 9, "there are only six");
    r.tap_name("key", "6");
    assert_eq!(r.view.screens.list.chosen, 599);
}
#[test]
fn another_list_another_number() {
    let mut r = box_of(Demo::large(600));
    let first = r.names("number")[0].clone();
    touch_number(&mut r, &first);
    r.tap_name("key", "B");
    // the library has changed under it
    r.demo = Demo::large(500);
    r.wait(400);
    assert!(r.names("key").is_empty());
    let first = r.names("number")[0].clone();
    touch_number(&mut r, &first);
    r.view.moved(&Some);
    r.wait(100);
    assert!(r.names("key").is_empty());
    // the tabs work while the keys are out, and they are gone afterwards
    let first = r.names("number")[0].clone();
    touch_number(&mut r, &first);
    r.tap_on(at::TABS[0]);
    r.tap_on(at::TABS[1]);
    assert_eq!(r.view.screens.page, Page::Shelf);
    assert!(r.names("key").is_empty());
}
