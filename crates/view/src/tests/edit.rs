// SPDX-License-Identifier: MIT
//! Names, lists and files that the owner changes.
use super::*;
use crate::screens::edit::{Naming, NEW};

fn lists(r: &mut Rig) {
    r.tap_on(at::TABS[1]);
    r.tap_on(at::TABS[1]);
    r.tap_name("choice", KOREAN.kinds[5]);
}
fn type_in(r: &mut Rig, keys: &str) {
    for k in keys.chars() {
        r.tap_name("key", &k.to_string());
    }
}

#[test]
fn a_new_list_can_share_the_page_with_numbered_lists_in_the_book() {
    let mut r = rig();
    r.demo.settings[Setting::Theme as usize] = skin::BOOK;
    r.view = View::new(fonts()).unwrap();
    r.due = 0;
    r.wait(500);
    r.view.screens.show(&r.demo, Shelf::Lists);
    r.due = 0;
    r.wait(500);
    // The first actual playlist is chosen, the command above it also needs a label.
    assert_eq!(r.view.screens.roll().chosen, 1);
    r.press(Keys::UP);
    r.press(Keys::A);
    assert_eq!(r.view.screens.naming.as_ref().map(|n| n.what), Some(Naming::New));
}

#[test]
fn the_open_list_and_its_chosen_song_wait_for_the_worker_on_restart() {
    let mut r = rig();
    r.view.screens.show(&r.demo, Shelf::List(1));
    r.due = 0;
    r.wait(500);
    r.keep(Keys::DOWN, 1250);
    r.wait(400);
    let saved = r.view.save();
    let wanted = r.view.screens.place().unwrap();
    assert!(wanted.1 > 2);

    let mut again = rig();
    again.view = View::with(fonts(), |_| Box::<Plain>::default()).unwrap();
    again.view.restore(&saved);
    while again.demo.rows(Shelf::Lists) > 0 {
        again.demo.obey(&Intent::ListThrow(0));
    }
    again.demo.lists_pending = true;
    again.due = 0;
    again.wait(500);
    // Exiting again before the lists arrive must not replace the saved position with the empty row.
    assert_eq!(again.view.save(), saved);
    again.demo = r.demo;
    again.demo.stamp = 77;
    again.due = 0;
    again.wait(500);
    assert_eq!(again.view.screens.shelf, Shelf::List(1));
    assert_eq!(again.view.screens.place(), Some(wanted));
}

#[test]
fn an_invalid_scroll_offset_does_not_overflow_on_the_way_back_to_a_list() {
    let mut r = rig();
    r.view.screens.show(&r.demo, Shelf::List(1));
    r.due = 0;
    r.wait(500);
    r.keep(Keys::DOWN, 600);
    r.wait(400);
    let mut saved = r.view.save();
    let wanted = r.view.screens.place().unwrap().1;
    assert!(wanted > 0);
    saved[11..15].copy_from_slice(&u32::MAX.to_le_bytes());
    r.view = View::with(fonts(), |_| Box::<Plain>::default()).unwrap();
    r.view.restore(&saved);
    r.due = 0;
    r.wait(500);
    assert_eq!(r.view.screens.place().unwrap().1, wanted);
}

#[test]
fn a_long_file_name_is_not_a_rename_until_it_is_edited() {
    let mut r = rig();
    let id = r.demo.now().id;
    let base = format!("{}끝", "가日Я".repeat(82));
    r.demo.songs[id as usize].file = format!("{base}.flac");
    r.tap_on(at::SMALL[3]);
    r.tap_name("choice", KOREAN.info);
    let s = r.view.screens.sheet.as_ref().unwrap();
    let at = s.line(s.facts.iter().position(|f| f.name == KOREAN.file).unwrap());
    r.tap_on(at);
    assert_eq!(r.view.screens.keyboard.text, base);
    r.press(Keys::A);
    assert!(r.view.screens.naming.is_some() && r.wishes().is_empty());
}

#[test]
fn a_half_swipe_and_a_tap_in_the_margin_both_dismiss_the_question() {
    let mut r = rig();
    lists(&mut r);
    let row = r.view.screens.row_place(&r.demo, 1);
    let y = row.middle().1;
    for (end, asks) in [(204.0, false), (84.0, true)] {
        r.drag((240.0, y), (end, y), 160);
        r.wait(350);
        if asks {
            assert!(r.view.screens.swiped.is_some_and(|s| s.asks()));
            r.tap(0.0, 239.0);
            r.wait(350);
        }
        assert!(r.view.screens.swiped.is_none());
        assert!(r.wishes().is_empty());
    }
}

#[test]
fn a_replacement_row_does_not_inherit_a_question_about_the_old_file() {
    let mut r = rig();
    let shelf = Shelf::Folder(4);
    r.view.screens.show(&r.demo, shelf);
    r.due = 0;
    r.wait(500);
    let y = r.view.screens.row_place(&r.demo, 2).middle().1;
    r.drag((250.0, y), (100.0, y), 200);
    r.wait(300);
    let yes = r.place("small", KOREAN.throw_sure);
    let Kind::Song(id) = r.demo.row(shelf, 0).unwrap().kind else { panic!() };
    r.demo.obey(&Intent::Throw(id));
    r.tap_on(yes);
    r.wait(350);
    assert_eq!(r.wishes(), []);
    assert!(r.view.screens.swiped.is_none());
}
#[test]
fn saving_is_not_confirmed_when_the_list_could_not_be_created() {
    let mut r = rig();
    r.tap_on(at::TABS[2]);
    r.tap_name("small", KOREAN.save);
    let mut out = Vec::new();
    r.view.frame(&r.demo, &Input { now: r.now + 16, dt: 16, keys: Keys::A, ..Input::default() }, &mut out);
    assert!(out.iter().any(|i| matches!(i, Intent::NewList(_, true))));
    // No room for another list: the shell says why but leaves the list count alone.
    r.demo.stamp += 1;
    r.now += 16;
    r.due = 0;
    r.wait(400);
    r.place("small", KOREAN.save);
}

#[test]
fn a_list_in_memory_does_not_confirm_a_queue_write() {
    let mut r = rig();
    r.tap_on(at::TABS[2]);
    r.tap_name("small", KOREAN.save);
    let mut out = Vec::new();
    r.view.frame(&r.demo, &Input { now: r.now + 16, dt: 16, keys: Keys::A, ..Input::default() }, &mut out);
    assert!(out.iter().any(|i| matches!(i, Intent::NewList(_, true))));
    // The shell adds the row immediately. The card can still refuse the write.
    r.demo.obey(&Intent::NewList("Unwritten".into(), false));
    r.now += 16;
    r.due = 0;
    r.wait(400);
    assert_eq!(r.view.screens.told, 0);
    r.demo.note.replace(Some(crate::model::Note::CardFull));
    r.wait(100);
    assert_eq!(r.view.screens.told, 0);
}

#[test]
fn the_queue_becomes_a_list_with_the_name_that_is_there_already() {
    let mut r = rig();
    r.tap_on(at::TABS[2]);
    r.tap_name("small", KOREAN.save);
    let name = r.view.screens.keyboard.text.clone();
    assert!(r.view.screens.naming.is_some() && !name.is_empty());
    assert!(r.wishes().is_empty());
    r.tap_name("key", KOREAN.save);
    assert_eq!((r.view.screens.page, r.wishes()), (Page::Queue, vec![Intent::NewList(name.clone(), true)]));
    r.place("small", KOREAN.saved);
    r.wait(2100);
    r.place("small", KOREAN.save);
    // the same once more, with B in place of the key: nothing
    r.tap_name("small", KOREAN.save);
    r.press(Keys::B);
    assert!(r.wishes().is_empty() && r.view.screens.page == Page::Queue && r.view.screens.naming.is_none());
    // what was typed for the search is still there
    assert_eq!(r.view.screens.keyboard.text, "");
}
#[test]
fn a_playlist_can_take_more_than_the_drawers_thousand_songs() {
    let mut demo = Demo::large(1_270);
    demo.songs.iter_mut().for_each(|s| s.broken = false);
    demo.songs[0].broken = true;
    let mut r = Rig::new(demo);
    lists(&mut r);
    r.tap_name("row", KOREAN.new_list);
    r.press(Keys::A);
    r.tap_name("small", KOREAN.put);
    r.shelf(1);
    r.wishes();
    for _ in 0..2 {
        r.tap_name("small", KOREAN.all);
        let songs = r.view.screens.asked.as_ref().unwrap();
        assert_eq!(songs.len(), 1_269);
        assert!(!songs.contains(&0));
    }
    r.tap_name("small", KOREAN.done);
    assert!(matches!(&r.wishes()[..], [Intent::ListAdd(_, songs)] if songs.len() == 1_269));
}
#[test]
fn a_new_list_is_filled_moved_emptied_named_and_thrown_away() {
    let mut r = rig();
    lists(&mut r);
    r.tap_name("row", KOREAN.new_list);
    assert_eq!(r.view.screens.naming.as_ref().map(|n| n.what), Some(Naming::New));
    r.press(Keys::A);
    let Some(Intent::NewList(name, false)) = r.wishes().pop() else { panic!() };
    // it stands open, ready to be filled
    let list = r.demo.rows(Shelf::Lists) - 1;
    assert_eq!((r.view.screens.shelf, r.view.screens.editing), (Shelf::List(list), true));
    assert_eq!(r.demo.title(Shelf::List(list)).0, name);
    r.tap_name("small", KOREAN.put);
    assert!(r.view.screens.into == Some(list) && r.view.screens.shelf == Shelf::Albums);
    let names = r.names("row");
    // the first touch chooses, the second puts in
    (0..4).for_each(|i| {
        r.tap_name("row", &names[i]);
        r.tap_name("row", &names[i]);
    });
    let n = r.view.screens.asked.as_ref().unwrap().len();
    assert!(n >= 3, "{n}");
    r.tap_name("small", KOREAN.done);
    assert!(matches!(&r.wishes()[..], [Intent::ListAdd(l, songs)] if *l == list && songs.len() == n));
    assert_eq!((r.view.screens.shelf, r.view.screens.editing), (Shelf::List(list), true));
    // the handle
    let names = r.names("row");
    let a = r.place("row", &names[0]);
    r.drag((a.x + a.w - 10.0, a.y + 12.0), (a.x + a.w - 10.0, a.y + 12.0 + 2.0 * a.h), 200);
    r.wait(300);
    assert_eq!(r.wishes(), [Intent::ListMove(list, 0, 2)]);
    assert_eq!(r.names("row")[2], names[0]);
    // out with one
    let a = r.place("row", &names[1]);
    r.drag((200.0, a.y + 10.0), (60.0, a.y + 10.0), 200);
    r.wait(500);
    assert_eq!(r.wishes(), [Intent::ListRemove(list, 0)]);
    assert_eq!(r.demo.rows(Shelf::List(list)), n as u32 - 1);
    // the name
    let above = r.view.screens.theme.places().all.y + 8.0;
    r.tap(40.0, above);
    assert_eq!(r.view.screens.naming.as_ref().map(|n| n.what), Some(Naming::List(list)));
    type_in(&mut r, "ㅅ");
    r.tap_name("key", KOREAN.save);
    assert_eq!(r.wishes(), [Intent::ListName(list, format!("{name}ㅅ"))]);
    assert!(r.view.screens.editing);
    r.press(Keys::B);
    assert!(!r.view.screens.editing && r.view.screens.shelf == Shelf::List(list));
    r.press(Keys::B);
    assert_eq!(r.view.screens.shelf, Shelf::Lists);
    // thrown away with two steps, and only then
    r.view.screens.list.nudge(9.0);
    r.wait(400);
    let row = r.place("row", &format!("{name}ㅅ"));
    let pull = |r: &mut Rig| r.drag((250.0, row.y + 10.0), (120.0, row.y + 10.0), 200);
    pull(&mut r);
    r.wait(300);
    r.place("small", KOREAN.throw_sure);
    r.press(Keys::B);
    r.wait(300);
    assert!(r.view.screens.swiped.is_none() && r.view.screens.shelf == Shelf::Lists && r.wishes().is_empty());
    pull(&mut r);
    r.wait(4000);
    assert!(r.view.screens.swiped.is_none() && r.wishes().is_empty());
    pull(&mut r);
    r.wait(200);
    r.tap_name("small", KOREAN.throw_sure);
    r.wait(300);
    assert_eq!(r.wishes(), [Intent::ListThrow(list)]);
    assert_eq!(r.demo.rows(Shelf::Lists), list);
    assert_ne!(NEW, list);
}
#[test]
fn a_file_is_thrown_away_from_its_folder_and_nowhere_else() {
    let mut r = rig();
    r.tap_on(at::TABS[1]);
    let row = r.names("row")[1].clone();
    let at = r.place("row", &row);
    r.drag((250.0, at.y + 8.0), (100.0, at.y + 8.0), 200);
    r.wait(300);
    assert!(r.view.screens.swiped.is_none() && r.wishes().is_empty());
    r.view.screens.show(&r.demo, Shelf::Folder(4));
    r.wait(300);
    // the way up stays where it is
    let at = r.place("row", KOREAN.up);
    r.drag((250.0, at.y + 8.0), (100.0, at.y + 8.0), 200);
    r.wait(300);
    assert!(r.view.screens.swiped.is_none());
    let row = r.names("row")[2].clone();
    let (at, n) = (r.place("row", &row), r.demo.rows(Shelf::Folder(4)));
    r.wishes();
    r.drag((250.0, at.y + 8.0), (100.0, at.y + 8.0), 200);
    r.wait(300);
    r.tap_name("small", KOREAN.throw_sure);
    r.wait(400);
    assert!(matches!(r.wishes()[..], [Intent::Throw(_)]));
    assert_eq!(r.demo.rows(Shelf::Folder(4)), n - 1);
}
#[test]
fn the_details_of_a_song_lead_to_its_lists_and_to_its_name() {
    let mut r = rig();
    let info = |r: &mut Rig| {
        r.tap_on(at::TABS[0]);
        r.tap_on(at::SMALL[3]);
        r.tap_name("choice", KOREAN.info);
    };
    let line = |r: &Rig, name| {
        let s = r.view.screens.sheet.as_ref().unwrap();
        s.line(s.facts.iter().position(|f| f.name == name).unwrap())
    };
    let id = r.demo.now().id;
    let homes = r.demo.homes(id);
    for (i, name) in [KOREAN.artist, KOREAN.album, KOREAN.folder].into_iter().enumerate() {
        info(&mut r);
        let at = line(&r, name);
        r.tap_on(at);
        r.wait(600);
        let s = &r.view.screens;
        let rows = s.rows(&r.demo);
        assert_eq!((s.page, Some(rows.shelf)), (Page::Shelf, homes[i]));
        assert_eq!(rows.get(&r.demo, &KOREAN, s.list.chosen).map(|r| r.kind), Some(Kind::Song(id)));
    }
    info(&mut r);
    let at = line(&r, KOREAN.title);
    r.tap_on(at);
    // a line that leads nowhere goes back to the menu like everything beside the sheet
    assert_eq!(r.view.screens.sheet.as_ref().map(|s| s.kind), Some(Sheets::Menu));
    r.press(Keys::B);
    info(&mut r);
    let at = line(&r, KOREAN.file);
    r.tap_on(at);
    let old = r.view.screens.keyboard.text.clone();
    // as it is: the key does not go down
    r.tap_name("key", KOREAN.save);
    assert!(r.view.screens.naming.is_some() && r.wishes().is_empty());
    type_in(&mut r, "ㄱㅏ");
    r.press(Keys::A);
    assert_eq!(r.wishes(), [Intent::Rename(id, format!("{old}가"))]);
    let s = &r.view.screens;
    assert!(s.page == Page::Play && s.sheet.as_ref().unwrap().facts.last().unwrap().value.contains("가."));
    // the buttons find the lines that lead somewhere
    r.press(Keys::DOWN);
    r.press(Keys::A);
    assert_eq!(r.view.screens.page, Page::Shelf);
}

#[test]
fn a_row_can_be_moved_and_removed_with_buttons_alone() {
    for list in [false, true] {
        let mut r = rig();
        if list {
            lists(&mut r);
            r.press(Keys::A);
            assert_eq!(r.view.screens.shelf, Shelf::List(0));
        } else {
            r.press(Keys::DOWN);
        }
        let at = r.view.screens.roll().chosen;
        let song = r.demo.row(r.view.screens.rows(&r.demo).shelf, at).unwrap().kind;
        r.press(Keys::SELECT | Keys::DOWN);
        assert_eq!(r.wishes(), [if list { Intent::ListMove(0, at, at + 1) } else { Intent::Move(at, at + 1) }]);
        assert_eq!(r.view.screens.roll().chosen, at + 1);
        assert_eq!(r.demo.row(r.view.screens.rows(&r.demo).shelf, at + 1).unwrap().kind, song);
        r.press(Keys::SELECT | Keys::UP);
        assert_eq!(r.wishes(), [if list { Intent::ListMove(0, at + 1, at) } else { Intent::Move(at + 1, at) }]);
        r.place("small", KOREAN.remove);
        r.keep(Keys::SELECT | Keys::LEFT, 800);
        r.wait(400);
        assert_eq!(r.wishes(), [if list { Intent::ListRemove(0, at) } else { Intent::Remove(at) }]);
    }
}

#[test]
fn the_playing_row_is_safe_and_select_alone_still_pushes() {
    let mut r = rig();
    r.tap_on(at::TABS[2]);
    r.press(Keys::SELECT | Keys::LEFT);
    assert!(r.wishes().is_empty());
    r.press(Keys::DOWN);
    r.press(Keys::SELECT);
    assert!(matches!(r.wishes().as_slice(), [Intent::Push(..)]));
    let at = r.view.screens.roll().chosen;
    r.tap_name("small", KOREAN.remove);
    r.wait(400);
    assert_eq!(r.wishes(), [Intent::Remove(at)]);
}

#[test]
fn a_pick_is_one_tap_and_the_queue_follows_tap_order() {
    let mut r = rig();
    r.shelf(1);
    // The saved position can be halfway through the library.
    let first = r.view.screens.roll().first();
    let songs = [3, 1, 2].map(|i| match r.demo.row(Shelf::Songs, first + i).unwrap().kind {
        Kind::Song(id) => id,
        _ => panic!(),
    });
    let was = r.demo.song();
    r.wishes();
    r.tap_name("small", KOREAN.select);
    r.tap_name("small", KOREAN.play);
    assert!(r.view.screens.picking);
    for i in [3, 2, 1, 2, 2] {
        let at = r.view.screens.row_place(&r.demo, first + i);
        if i == 1 {
            r.tap(at.x + 14.0, at.middle().1);
        } else {
            r.tap_on(at);
        }
    }
    assert_eq!(r.view.screens.asked.as_deref(), Some(&songs[..]));
    assert_eq!(r.demo.song(), was);
    assert!(r.wishes().is_empty());
    for label in ["1", "2", "3"] {
        assert!(r.on("small").iter().any(|s| s == label));
    }
    r.tap_name("small", KOREAN.play);
    assert_eq!(r.wishes(), [Intent::PlayPicked(songs.to_vec())]);
    assert!(!r.view.screens.picking);
    assert_eq!(r.view.screens.page, Page::Queue);
    assert_eq!(r.demo.song(), Some(songs[0]));
    assert_eq!(r.demo.rows(Shelf::Queue), 3);
    assert_eq!(r.view.screens.roll().chosen, 0);
    r.tap_name("small", KOREAN.save);
    assert_eq!(r.view.screens.naming.as_ref().map(|n| n.what), Some(Naming::Queue));
}

#[test]
fn pick_by_keys_or_cancel_without_changing_the_queue() {
    let mut r = rig();
    r.shelf(1);
    let old = r.demo.song();
    r.wishes();
    r.press(Keys::X);
    r.press(Keys::UP);
    r.press(Keys::UP);
    r.press(Keys::A);
    assert!(r.view.screens.picking);
    r.press(Keys::A);
    r.press(Keys::DOWN);
    r.press(Keys::A);
    let picked = r.view.screens.asked.clone().unwrap();
    assert_eq!(picked.len(), 2);
    r.press(Keys::B);
    assert!(!r.view.screens.picking);
    assert_eq!(r.view.screens.asked, None);
    assert_eq!(r.demo.song(), old);
    assert!(r.wishes().is_empty());

    r.tap_name("small", KOREAN.select);
    r.press(Keys::A);
    r.tap_name("small", "취소");
    assert!(r.wishes().is_empty());
    r.tap_name("small", KOREAN.select);
    r.press(Keys::A);
    r.press(Keys::UP);
    r.press(Keys::A);
    r.press(Keys::SELECT);
    assert_eq!(r.wishes(), [Intent::PlayPicked(picked.into_iter().rev().collect())]);
}

#[test]
fn picks_span_shelves_and_search_but_do_not_leak_into_another_page() {
    let mut r = rig();
    r.shelf(1);
    r.tap_name("small", KOREAN.select);
    r.press(Keys::A);
    let first = r.view.screens.asked.clone().unwrap();
    assert_eq!(first.len(), 1);
    r.shelf(0);
    r.tap_name("small", KOREAN.all);
    let album = r.view.screens.asked.clone().unwrap();
    assert!(album.starts_with(&first) && album.len() > 1);
    r.tap_name("small", KOREAN.all);
    r.press(Keys::Y);
    assert_eq!(r.view.screens.page, Page::Search);
    assert_eq!(r.view.screens.asked.as_ref(), Some(&album));
    r.press(Keys::B);
    r.tap_on(at::TABS[2]);
    assert_eq!(r.view.screens.page, Page::Queue);
    assert!(!r.view.screens.picking);
    assert!(r.view.screens.asked.is_none());
    assert!(!r.wishes().iter().any(|i| matches!(i, Intent::PlayPicked(_) | Intent::ListAdd(..) | Intent::Push(..))));
}

#[test]
fn all_picks_skip_bad_songs_keep_the_first_pick_and_observe_the_list_limit() {
    let mut demo = Demo::large(5_100);
    demo.songs[0].broken = true;
    let mut r = Rig::new(demo);
    r.shelf(1);
    r.tap_name("small", KOREAN.select);
    r.press(Keys::DOWN);
    r.press(Keys::DOWN);
    r.press(Keys::A);
    let first = r.view.screens.asked.as_ref().unwrap()[0];
    r.tap_name("small", KOREAN.all);
    r.tap_name("small", KOREAN.all);
    let picked = r.view.screens.asked.as_ref().unwrap();
    assert_eq!(picked.len(), r.demo.list_limit());
    assert_eq!(picked[0], first);
    assert!(!picked.contains(&0));
    let mut unique = picked.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), picked.len());
}

#[test]
fn search_results_can_start_a_selection_or_extend_one_without_playing() {
    let mut r = rig();
    r.press(Keys::Y);
    type_in(&mut r, "ㅇㅕㄹㅡㅁ");
    r.press(Keys::B);
    assert_eq!((r.view.screens.page, r.view.screens.typing), (Page::Search, false));
    let mut expected = Vec::new();
    r.demo.select_all(Shelf::Found, &mut expected, r.demo.list_limit());
    assert!(!expected.is_empty());
    r.wishes();
    r.tap_name("small", KOREAN.select);
    r.tap_name("small", KOREAN.all);
    assert_eq!(r.view.screens.asked.as_ref(), Some(&expected));
    r.press(Keys::B);
    assert_eq!(r.view.screens.page, Page::Shelf);
    r.press(Keys::Y);
    r.press(Keys::B);
    r.tap_name("small", KOREAN.all);
    assert_eq!(r.view.screens.asked.as_ref(), Some(&expected));
    assert!(r.wishes().is_empty());
    r.tap_name("small", KOREAN.play);
    assert_eq!(r.wishes(), [Intent::PlayPicked(expected)]);
}

#[test]
fn picking_from_an_existing_playlist_does_not_edit_that_playlist() {
    let mut r = rig();
    r.view.screens.show(&r.demo, Shelf::List(1));
    r.due = 0;
    r.wait(500);
    let original = r.demo.rows(Shelf::List(1));
    assert!(original > 2);
    r.wishes();
    r.tap_name("small", KOREAN.select);
    r.press(Keys::A);
    r.press(Keys::DOWN);
    r.press(Keys::A);
    r.press(Keys::SELECT);
    assert!(matches!(r.wishes().as_slice(), [Intent::PlayPicked(v)] if v.len() == 2));
    assert_eq!(r.demo.rows(Shelf::List(1)), original);
}

#[test]
fn a_drop_on_the_played_part_of_the_queue_previews_the_actual_destination() {
    let mut r = rig();
    r.tap_on(at::TABS[2]);
    let now = r.demo.at as u32;
    let from = now + 2;
    let pos = r.view.screens.row_place(&r.demo, from);
    let start = (pos.x + pos.w - 10.0, pos.middle().1);
    let y = r.view.screens.row_place(&r.demo, now - 1).middle().1;
    let moving = r.demo.row(Shelf::Queue, from).unwrap().kind;
    r.drag(start, (start.0, y), 320);
    r.wait(450);
    assert_eq!(r.wishes(), [Intent::Move(from, now + 1)]);
    assert_eq!(r.view.screens.queue.chosen, now + 1);
    assert_eq!(r.demo.row(Shelf::Queue, now + 1).unwrap().kind, moving);
}

#[test]
fn a_drag_on_the_playing_row_never_queues_a_move() {
    let mut r = rig();
    r.tap_on(at::TABS[2]);
    let now = r.demo.at as u32;
    let pos = r.view.screens.row_place(&r.demo, now);
    let start = (pos.x + pos.w - 10.0, pos.middle().1);
    r.drag(start, (start.0, start.1 + pos.h * 1.25), 300);
    assert!(r.view.screens.carried.is_none());
    r.wait(360);
    assert!(r.wishes().is_empty());
    assert_eq!(r.demo.at as u32, now);
}

#[test]
fn a_queue_change_under_a_held_handle_cannot_move_its_replacement() {
    for ended in [false, true] {
        let mut r = rig();
        r.tap_on(at::TABS[2]);
        let from = r.demo.at as u32 + 1;
        let pos = r.view.screens.row_place(&r.demo, from);
        let start = (pos.x + pos.w - 9.0, pos.middle().1);
        let end = (start.0, start.1 + pos.h * 1.15);
        let kind = r.demo.row(Shelf::Queue, from).unwrap().kind;
        r.drag(start, end, 180);
        assert!(r.view.screens.carried.is_some());
        r.demo.obey(&if ended { Intent::Next } else { Intent::Remove(from) });
        let new = r.demo.row(Shelf::Queue, from).unwrap();
        assert!(new.playing || new.kind != kind);
        r.hold(end.0, end.1, 80);
        assert!(r.view.screens.carried.is_none());
        r.wait(340);
        assert!(r.wishes().is_empty());
    }
}

#[test]
fn a_song_held_at_the_edge_stays_whole_and_drops_on_the_visible_row() {
    for large in [0, 1] {
        let mut r = rig();
        r.demo.settings[Setting::Letters as usize] = large;
        r.tap_on(at::TABS[2]);
        let from = r.demo.at as u32 + 1;
        let pos = r.view.screens.row_place(&r.demo, from);
        let start = (pos.x + pos.w - 9., pos.middle().1);
        let (field, row, _) = r.view.screens.field(&r.demo);
        let bottom = (start.0, field.y + field.h + 8.);
        let first = r.view.screens.queue.top();
        r.drag(start, bottom, 260);
        for _ in 0..18 {
            r.frame(Some(bottom));
            let c = r.view.screens.carried.unwrap();
            assert!(c.y >= 0. && c.y + row <= field.h, "y {} h {row} field {}", c.y, field.h);
        }
        assert!(r.view.screens.queue.top() > first);
        r.drag(bottom, (start.0, field.y - 6.), 200);
        for _ in 0..28 {
            r.frame(Some((start.0, field.y - 6.)));
            let c = r.view.screens.carried.unwrap();
            assert!(c.y >= 0. && c.y + row <= field.h);
        }
        let c = r.view.screens.carried.unwrap();
        assert!((c.gap - from as f32).abs() < 0.05);
        assert_eq!(c.y, r.view.screens.queue.y(from));
        r.wait(400);
        assert!(r.wishes().is_empty());
    }
}

#[test]
fn another_scan_does_not_jump_to_the_first_copy_of_a_playlist_row() {
    let mut r = rig();
    let list = r.demo.rows(Shelf::Lists);
    r.demo.obey(&Intent::SavePicked("Repeated".into(), (0..64).map(|i| i % 3).collect()));
    let shelf = Shelf::List(list);
    r.view.screens.show(&r.demo, shelf);
    r.due = 0;
    r.wait(500);
    r.keep(Keys::DOWN, 1250);
    r.wait(400);
    let before = r.view.screens.place().unwrap();
    assert!(before.1 > 6);
    r.demo.obey(&Intent::NewList("Another".into(), false));
    r.view.moved(&Some);
    r.due = 0;
    r.wait(500);
    assert_eq!(r.view.screens.place(), Some(before));

    r.demo.obey(&Intent::ListRemove(list, 0));
    r.view.moved(&Some);
    r.due = 0;
    r.wait(500);
    assert_eq!(r.view.screens.place(), Some((shelf, before.1 - 1, before.2 - 1)));
}
