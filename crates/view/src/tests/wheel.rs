//! The wheel: a finger that goes round, well and badly
use super::*;
use crate::{skin::Way, words};
use core::f32::consts::TAU;

const STEP: f32 = TAU / 21.0;

fn over(demo: Demo) -> Rig {
    let mut r = Rig::new(demo);
    r.view = View::with(fonts(), |_| Box::new(Plain::with(Way::Wheel))).unwrap();
    r.demo.settings[Setting::Clicks as usize] = 2;
    r.wait(400);
    r.tap_on(at::TABS[1]);
    assert_eq!(r.view.screens.page, Page::Wheel);
    r.wishes();
    r
}
/// All songs of the card, the first one chosen
fn songs(demo: Demo) -> Rig {
    let mut r = over(demo);
    r.view.screens.put((Shelf::Songs, 0, 0));
    r.tap_on(at::TABS[1]);
    r.tap_name("choice", words::KOREAN.kinds[1]);
    assert_eq!(r.view.screens.wheel.chosen(), 0);
    r
}
fn on_ring(a: f32, r: f32) -> (f32, f32) {
    let ((x, y), _, _) = at::WHEEL;
    (x + r * a.sin(), y - r * a.cos())
}
/// Turns by so many radians, a sixtieth of a second for each `by`-th of a step, and lets go. Sounds that were heard.
fn turn(r: &mut Rig, far: f32, parts: f32) -> usize {
    let was = r.sounds;
    let n = (far.abs() / STEP * parts).ceil() as i32;
    let n = n.min(4000);
    (0..=n).for_each(|i| {
        r.frame(Some(on_ring(0.4 + far * i as f32 / n as f32, 60.0)));
    });
    r.wait(60);
    r.sounds - was
}
fn at_row(r: &Rig) -> u32 {
    r.view.screens.wheel.chosen()
}

#[test]
fn a_turn_is_twenty_one_steps() {
    let mut r = songs(Demo::large(600));
    r.wishes();
    // very slowly: a step for each part of the ring, and a click for each step
    assert_eq!(turn(&mut r, TAU + 0.02, 30.0), 21);
    assert_eq!(at_row(&r), 21);
    // at an ordinary speed, there and back: nothing is lost on the way
    for _ in 0..5 {
        turn(&mut r, 2.0 * TAU + 0.05, 8.0);
        turn(&mut r, -2.0 * TAU - 0.05, 8.0);
    }
    assert_eq!(at_row(&r), 21);
    // before the first row there is none, and it makes no noise
    turn(&mut r, -3.0 * TAU, 8.0);
    assert_eq!(at_row(&r), 0);
    assert_eq!(turn(&mut r, -TAU, 8.0), 0);
    assert_eq!(r.wishes(), [], "turning plays nothing and presses nothing");
}
#[test]
fn a_finger_that_trembles_turns_nothing() {
    let mut r = songs(Demo::large(600));
    turn(&mut r, 5.4 * STEP, 8.0);
    let was = at_row(&r);
    // at rest on the ring, a point or two to and fro for a long time
    for i in 0..600 {
        let a = 1.2 + 0.03 * ((i * 7) % 5) as f32 / 5.0;
        r.frame(Some(on_ring(a, 58.0 + (i % 3) as f32)));
    }
    r.wait(60);
    assert_eq!(at_row(&r), was);
    // on the edge between two steps: it does not go to and fro with it
    r.wait(400);
    let sounds = r.sounds;
    (0..40).for_each(|i| {
        r.frame(Some(on_ring(1.0 + 0.02 * i as f32, 60.0)));
    });
    let (there, heard) = (at_row(&r), r.sounds - sounds);
    for i in 0..300 {
        r.frame(Some(on_ring(1.78 + 0.05 * (i % 2) as f32, 60.0)));
    }
    assert!(at_row(&r).abs_diff(there) <= 1 && r.sounds - sounds <= heard + 1);
}
#[test]
fn a_bad_glass_and_the_way_across_the_middle() {
    let mut r = songs(Demo::large(600));
    turn(&mut r, 10.0 * STEP + 0.05, 10.0);
    let was = at_row(&r);
    // single points that jump to the other side, under a finger that rests after turning
    (0..10).for_each(|i| {
        r.frame(Some(on_ring(1.8 + 0.02 * i as f32, 60.0)));
    });
    for i in 0..40 {
        let a = if i % 5 == 4 { 2.0 + TAU / 2.0 } else { 2.0 };
        r.frame(Some(on_ring(a, 60.0)));
    }
    r.wait(400);
    assert!(at_row(&r).abs_diff(was) <= 1, "{} {was}", at_row(&r));
    // straight across the middle: half a turn has not been made
    let was = at_row(&r);
    r.drag(on_ring(1.5, 70.0), on_ring(1.5, -70.0), 300);
    r.wait(400);
    assert!(at_row(&r).abs_diff(was) <= 1, "{} {was}", at_row(&r));
    assert_eq!(r.wishes(), []);
    // out of the ring while it turns: it goes on
    let was = at_row(&r);
    (0..=80).for_each(|i| {
        let k = i as f32 / 80.0;
        r.frame(Some(on_ring(0.4 + 8.05 * STEP * k, 60.0 + 50.0 * k)));
    });
    r.wait(400);
    assert_eq!(at_row(&r), was + 8);
}
#[test]
fn pressing_and_turning_exclude_each_other() {
    let mut r = over(Demo::new());
    r.tap_name("ring", ">>");
    r.tap_name("ring", "<<");
    r.tap_name("ring", ">");
    assert_eq!(r.wishes(), [Intent::Next, Intent::Prev, Intent::Toggle]);
    // from the key onwards it is a turn, and back on the key it stays one
    r.drag(on_ring(1.4, 60.0), on_ring(1.8, 60.0), 200);
    r.wait(100);
    (0..60).for_each(|i| {
        r.frame(Some(on_ring(1.57 + 0.5 * (i as f32 / 59.0 * TAU / 2.0).sin(), 60.0)));
    });
    r.wait(300);
    assert_eq!(r.wishes(), []);
    // from the middle outwards nothing turns, and nothing is opened either
    let (row, page) = (at_row(&r), r.view.screens.wheel.shelf());
    r.drag(at::WHEEL.0, on_ring(1.0, 75.0), 200);
    (0..60).for_each(|i| {
        r.frame(Some(on_ring(1.0 + 0.05 * i as f32, 75.0)));
    });
    r.wait(300);
    assert_eq!((at_row(&r), r.view.screens.wheel.shelf()), (row, page));
    // held it goes through the song, and does not skip as well
    let (x, y) = on_ring(TAU / 4.0, 57.0);
    r.hold(x, y, 1200);
    r.wait(300);
    let all = r.wishes();
    assert!(all.len() > 1 && all.iter().all(|i| matches!(i, Intent::SeekBy(5000))), "{all:?}");
    // the corners of its place are no keys
    r.tap(80.0, 36.0);
    assert_eq!(r.wishes(), []);
}
#[test]
fn letters_when_it_is_quick() {
    let mut r = songs(Demo::large(20_000));
    let quiet = r.sounds;
    let from = r.now;
    // two turns a second
    let n = 60;
    let mut large = 0;
    for i in 0..=3 * n {
        r.frame(Some(on_ring(2.0 * TAU * i as f32 / n as f32, 60.0)));
        large += SEEN.with(|s| s.borrow().iter().any(|s| s.0 == "large")) as u32;
    }
    let heads: Vec<_> = r.demo.heads(Shelf::Songs).to_vec();
    assert!(heads.iter().any(|h| h.row == at_row(&r)), "it stands on the first of a letter: {}", at_row(&r));
    assert!(large > 10 && at_row(&r) > 5000, "{large} {}", at_row(&r));
    // no more than twenty-five clicks a second
    let ms = r.now - from;
    assert!(r.sounds - quiet <= ms as usize / 40 + 1, "{} in {ms}", r.sounds - quiet);
    // the letter goes, then all is still
    r.wait(1500);
    assert!(r.seen("large").is_empty());
    r.demo.status.date.sec = 0;
    assert_eq!(r.idle(20_000), (0, 0));
    // slowly again it is single rows
    let was = at_row(&r);
    turn(&mut r, 3.0 * STEP + 0.05, 20.0);
    assert_eq!(at_row(&r), was + 3);
    // as fast as a hand can, both ways, and the ends hold
    turn(&mut r, 40.0 * TAU, 0.8);
    turn(&mut r, -80.0 * TAU, 0.8);
    assert_eq!(at_row(&r), 0);
}
#[test]
fn in_and_out() {
    let mut r = over(Demo::new());
    // out to the kinds of lists, and further to the song
    r.tap_name("ring", "MENU");
    assert_eq!(r.names("over"), ["목록"]);
    assert_eq!(r.names("way")[..3], KOREAN.kinds[..3]);
    assert_eq!(r.chosen("way"), KOREAN.kinds[0]);
    turn(&mut r, 2.0 * STEP + 0.05, 12.0);
    assert_eq!(r.chosen("way"), KOREAN.kinds[2]);
    // an artist, one of the songs, and that is played
    r.tap_name("ring", "o");
    assert_eq!(r.names("over"), [KOREAN.kinds[2]]);
    turn(&mut r, 3.0 * STEP + 0.05, 12.0);
    let artist = r.chosen("way");
    r.tap_name("ring", "o");
    assert_eq!(r.names("over"), std::slice::from_ref(&artist));
    assert_eq!(r.wishes(), []);
    r.press(Keys::DOWN);
    r.press(Keys::A);
    assert!(matches!(r.wishes()[..], [Intent::Play(Shelf::Artist(_), 1)]));
    // back: the artist one came from is the chosen one
    r.press(Keys::B);
    assert_eq!(r.chosen("way"), artist);
    r.tap_name("ring", "MENU");
    assert_eq!(r.chosen("way"), KOREAN.kinds[2]);
    r.tap_name("ring", "MENU");
    assert_eq!(r.view.screens.page, Page::Play);
    // and it is still there after a look elsewhere
    r.press(Keys::B);
    assert_eq!(r.chosen("way"), KOREAN.kinds[2]);
}
#[test]
fn through_the_song() {
    let mut r = songs(Demo::large(600));
    turn(&mut r, 4.0 * STEP + 0.05, 12.0);
    r.tap_name("ring", "o");
    assert!(matches!(r.wishes()[..], [Intent::Play(Shelf::Songs, 4)]));
    r.demo.state = Playing::Paused;
    r.wait(200);
    // once more on the song that plays: now it turns through that
    r.tap_name("ring", "o");
    assert_eq!(r.on("ring"), ["o"]);
    let from = r.demo.now().ms;
    turn(&mut r, 6.0 * STEP + 0.05, 14.0);
    r.wait(200);
    let all = r.wishes();
    assert!(matches!(all[..], [Intent::Seek(ms)] if ms.abs_diff(from + 30_000) < 1000), "{all:?} from {from}");
    assert_eq!(at_row(&r), 4);
    // over the end of the song there is nothing
    turn(&mut r, 20.0 * TAU, 10.0);
    let len = r.demo.now().len_ms;
    assert!(matches!(r.wishes()[..], [Intent::Seek(ms)] if ms < len));
    // MENU ends that and stays where it is
    r.tap_name("ring", "MENU");
    assert!(r.on("ring").is_empty());
    assert_eq!((at_row(&r), r.view.screens.wheel.shelf()), (4, Some(Shelf::Songs)));
}
#[test]
fn the_ordinary_lists_are_there_too() {
    let mut r = songs(Demo::large(600));
    turn(&mut r, 9.0 * STEP + 0.05, 12.0);
    let name = r.chosen("way");
    r.tap_on(at::SHOW);
    assert_eq!((r.view.screens.page, r.view.screens.shelf), (Page::Shelf, Shelf::Songs));
    assert_eq!((r.view.screens.list.chosen, r.chosen("row")), (9, name));
    // and it stays so, until the wheel is wanted again
    r.tap_on(at::TABS[0]);
    r.tap_on(at::TABS[1]);
    assert_eq!(r.view.screens.page, Page::Shelf);
    r.press(Keys::DOWN);
    let name = r.chosen("row");
    r.press(Keys::X);
    r.tap_name("choice", "휠");
    assert_eq!(r.view.screens.page, Page::Wheel);
    assert_eq!(r.chosen("way"), name);
    // a card without music, and a list that has become shorter under the hand
    r.demo = Demo::empty();
    r.view.moved(&|_| None);
    r.wait(400);
    r.tap_name("ring", "o");
    turn(&mut r, TAU, 8.0);
    r.press(Keys::A);
    r.tap_name("ring", "MENU");
    assert_eq!(r.view.screens.page, Page::Wheel);
}

fn playing_wheel(id: i32) -> Rig {
    let mut r = Rig::new(Demo::new());
    r.view = View::new(fonts()).unwrap();
    r.demo.settings[Setting::Theme as usize] = id;
    r.wait(400);
    r.wishes();
    assert!(r.view.screens.play_wheel());
    r
}

#[test]
fn both_player_wheels_seek_once_and_give_access_to_the_wide_controls() {
    for id in [3, 26] {
        let mut r = playing_wheel(id);
        let from = r.demo.now().ms;
        turn(&mut r, 4.0 * STEP + 0.05, 12.0);
        let all = r.wishes();
        assert!(matches!(all[..], [Intent::Seek(ms)] if ms.abs_diff(from + 20_000) < 1000), "{all:?} from {from}");
        r.tap(160., 115.);
        assert!(r.view.screens.wheel.controls);
        r.tap_on(at::TABS[0]);
        assert!(r.view.screens.play_wheel());
        r.tap(220., 115.);
        r.tap(100., 115.);
        r.tap(160., 175.);
        assert_eq!(r.wishes(), [Intent::Next, Intent::Prev, Intent::Toggle]);
        r.tap(160., 55.);
        assert_eq!(r.view.screens.page, Page::Wheel);
    }
}

#[test]
fn a_player_wheel_cannot_seek_the_following_song() {
    for id in [3, 26] {
        let mut r = playing_wheel(id);
        for i in 0..=48 {
            r.frame(Some(on_ring(0.4 + 1.2 * i as f32 / 48., 60.)));
        }
        assert!(matches!(r.view.screens.wheel.scrub, Some((_, Some(_)))));
        assert!(r.wishes().is_empty());
        r.demo.obey(&Intent::Next);
        r.wait(80);
        assert_eq!(r.view.screens.wheel.scrub, None);
        assert!(r.wishes().is_empty());
    }
}

#[test]
fn selecting_from_the_wheel_uses_the_current_shelf_and_opens_the_queue() {
    let mut r = songs(Demo::new());
    r.press(Keys::X);
    r.tap_name("choice", words::KOREAN.select);
    assert_eq!(r.view.screens.page, Page::Shelf);
    assert!(r.view.screens.picking);
    assert_eq!(r.view.screens.shelf, Shelf::Songs);
    r.wishes();
    r.press(Keys::A);
    r.press(Keys::DOWN);
    r.press(Keys::A);
    r.press(Keys::SELECT);
    assert_eq!(r.view.screens.page, Page::Queue);
    assert!(matches!(r.wishes().as_slice(), [Intent::PlayPicked(v)] if v.len() == 2));
}

fn reopened(r: &Rig) -> Rig {
    let saved = r.view.save();
    let mut a = Rig::new(Demo::new());
    a.view = View::with(fonts(), |_| Box::new(Plain::with(Way::Wheel))).unwrap();
    a.view.restore(&saved);
    a.due = 0;
    a.wait(650);
    a.wishes();
    a
}

#[test]
fn restart_on_the_outer_menu_preserves_the_category() {
    let mut r = over(Demo::new());
    r.press(Keys::B);
    r.press(Keys::DOWN);
    r.press(Keys::DOWN);
    assert_eq!(r.view.screens.wheel.shelf(), None);
    let mut a = reopened(&r);
    assert_eq!(a.view.screens.page, Page::Wheel);
    assert_eq!(a.view.screens.wheel.shelf(), None);
    assert_eq!(a.chosen("way"), r.chosen("way"));
    a.press(Keys::A);
    assert_eq!(a.view.screens.wheel.shelf(), Some(Shelf::Artists));
}

#[test]
fn restart_distinguishes_the_album_index_from_its_track_list() {
    let mut r = over(Demo::new());
    r.press(Keys::DOWN);
    let album = r.view.screens.wheel.chosen();
    assert_eq!(r.view.screens.wheel.shelf(), Some(Shelf::Albums));
    let mut a = reopened(&r);
    assert_eq!(a.view.screens.wheel.shelf(), Some(Shelf::Albums));
    assert_eq!(a.view.screens.wheel.chosen(), album);
    a.press(Keys::A);
    assert_eq!(a.view.screens.wheel.shelf(), Some(Shelf::Album(album)));
    a.press(Keys::DOWN);
    let mut b = reopened(&a);
    assert_eq!(b.view.screens.wheel.shelf(), Some(Shelf::Album(album)));
    assert_eq!(b.chosen("way"), a.chosen("way"));
    b.press(Keys::B);
    assert_eq!(b.view.screens.wheel.shelf(), Some(Shelf::Albums));
    b.view.moved(&Some);
    b.due = 0;
    b.wait(320);
    assert_eq!(b.view.screens.wheel.shelf(), Some(Shelf::Albums));
    assert_eq!(b.view.screens.wheel.chosen(), album);
}
