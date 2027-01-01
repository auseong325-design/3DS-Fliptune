// SPDX-License-Identifier: GPL-3.0-only
//! What the owner changes: lists, names, files into the tin. On the screens at once, on the card soon after, and never half.
use super::*;
use ft_library::lists::List;
use ft_view::model::{Kind, Note, Playing};
use ft_view::Shelf;

const LIST: &str = "/3ds/Fliptune/lists/";

/// Everything that was changed is on the card.
fn calm(b: &mut Bench) {
    b.until("the card", |b| b.p.worker.calm());
    b.run(100);
}
fn list(b: &Bench, name: &str) -> u32 {
    b.shown().lists.all.iter().position(|l| l.name == name).unwrap() as u32
}
fn titles(b: &Bench, s: Shelf) -> Vec<String> {
    (0..b.shown().rows(s)).map(|i| b.shown().row(s, i).unwrap().name.into()).collect()
}
fn id(b: &Bench, title: &str) -> u32 {
    (0..b.shown().lib.len() as u32).find(|&i| b.shown().lib.song(i).title == title).unwrap()
}
fn text(b: &Bench, path: &str) -> String {
    String::from_utf8(b.fake.mem.read(path, 1 << 20).unwrap()).unwrap()
}
/// The lists as the next start will find them
fn again(b: Bench) -> Bench {
    let mut b = Bench::ready(b.leave());
    b.until("lists", |b| b.shown().listed && b.p.worker.calm());
    b
}

#[test]
fn discarding_an_unwritten_list_leaves_a_neighbour_with_its_name() {
    for rename in [false, true] {
        let mut b = Bench::ready(music(1, 3, 60_000));
        b.until("lists", |b| b.shown().listed);
        calm(&mut b);
        if rename {
            b.wish(Intent::NewList("old".into(), false));
            calm(&mut b);
            b = again(b);
        }
        let other = format!("{LIST}taken.m3u8");
        b.fake.mem.put(&other, *b"neighbour");
        let edit = if rename { Intent::ListName(0, "taken".into()) } else { Intent::NewList("taken".into(), false) };
        b.view().unwrap().wishes.extend([edit, Intent::ListThrow(0)]);
        b.fake.wakes[MAIN].store(true, Relaxed);
        b.main();
        let m = b.leave();
        assert_eq!(m.read(&other, 50).unwrap(), b"neighbour");
        assert_eq!(m.size(&format!("{LIST}old.m3u8")), Err(Error::Missing));
    }
}
#[test]
fn a_full_list_says_how_many_songs_were_kept() {
    let mut b = Bench::ready(music(1, 2, 60_000));
    b.until("lists", |b| b.shown().listed);
    let limit = ft_library::lists::LONGEST;
    b.wish(Intent::NewList("가득".into(), false));
    b.wish(Intent::ListAdd(0, vec![0; limit - 1]));
    assert_eq!(b.shown().note(), None);
    b.wish(Intent::ListAdd(0, vec![1, 0]));
    assert_eq!(b.shown().rows(Shelf::List(0)), limit as u32);
    assert_eq!(b.shown().note(), Some(Note::NotAll(limit as u32)));
    assert_eq!(b.shown().row(Shelf::List(0), limit as u32 - 1).unwrap().kind, Kind::Song(1));
}
#[test]
fn a_list_is_made_and_changed() {
    let mut b = Bench::ready(music(3, 3, 60_000));
    b.until("lists", |b| b.shown().listed);
    b.wish(Intent::PlayAll(Shelf::Album(1), false));
    b.wish(Intent::NewList("밤: 길".into(), true));
    b.wish(Intent::NewList("밤: 길".into(), false));
    assert_eq!(titles(&b, Shelf::Lists), ["밤: 길", "밤: 길 2"], "at once");
    b.wish(Intent::ListMove(0, 2, 0));
    b.wish(Intent::ListRemove(0, 1));
    let more = vec![id(&b, "Song 2-1"), id(&b, "Song 2-1")];
    b.wish(Intent::ListAdd(1, more));
    calm(&mut b);
    assert!(b.loud);
    assert_eq!(titles(&b, Shelf::List(0)), ["Song 1-3", "Song 1-2"]);
    let first = text(&b, &format!("{LIST}밤_ 길.m3u8"));
    assert!(first.contains("\n../../../Music/Album 001/03 Song 1-3.au\n"), "{first}");
    b.wish(Intent::ListName(1, "낮".into()));
    calm(&mut b);
    let mut b = again(b);
    assert_eq!(titles(&b, Shelf::Lists), ["낮", "밤: 길"]);
    let i = list(&b, "낮");
    assert_eq!(titles(&b, Shelf::List(i)), ["Song 2-1", "Song 2-1"]);
    // it plays under its own name after the start, too
    b.wish(Intent::Play(Shelf::List(i), 1));
    assert_eq!(b.title(), "Song 2-1");
    // thrown away, and back out of the tin
    b.wish(Intent::ListThrow(i));
    assert_eq!(titles(&b, Shelf::Lists), ["밤: 길"]);
    calm(&mut b);
    assert_eq!(b.fake.mem.size(&format!("{LIST}낮.m3u8")), Err(Error::Missing));
    let tin = ft_drawer::store::list(&*b.fake.mem, "Trash").unwrap();
    assert_eq!(tin.len(), 1);
    ft_drawer::store::restore(&*b.fake.mem, &tin[0]).unwrap();
    b.wish(Intent::Look);
    b.until("it is back", |b| b.shown().rows(Shelf::Lists) == 2);
    assert_eq!(titles(&b, Shelf::Lists), ["낮", "밤: 길"]);
}
#[test]
fn a_list_from_elsewhere_goes_into_the_tin_before_its_first_change() {
    let m = music(2, 2, 60_000);
    let old = "#EXTM3U\r\n# mine\r\nAlbum 000\\01 Song 0-1.au\r\ngone.mp3\r\nAlbum 001\\02 Song 1-2.au\r\n";
    m.put("/Music/old.m3u", old.as_bytes());
    let mut b = Bench::ready(m);
    b.until("lists", |b| b.shown().rows(Shelf::Lists) == 1);
    b.wish(Intent::ListMove(0, 1, 0));
    calm(&mut b);
    assert_eq!(b.fake.mem.size("/Music/old.m3u"), Err(Error::Missing));
    let new = text(&b, "/Music/old.m3u8");
    assert!(new.contains("# mine\n") && new.contains("\ngone.mp3\n"), "{new}");
    let tin = ft_drawer::store::list(&*b.fake.mem, "Trash").unwrap();
    assert_eq!((tin.len(), &*tin[0].from), (1, "/Music/old.m3u"));
    assert_eq!(text(&b, &tin[0].path()), old);
    b.wish(Intent::ListMove(0, 1, 0));
    calm(&mut b);
    assert_eq!(ft_drawer::store::list(&*b.fake.mem, "Trash").unwrap().len(), 1, "only once");
    let b = again(b);
    assert_eq!(titles(&b, Shelf::List(0)), ["Song 0-1", "Song 1-2"]);
}
#[test]
fn taking_all_walks_a_folder_once_and_skips_missing_and_broken_files() {
    let mut b = Bench::ready(music(3, 4, 10_000));
    b.until("lists", |b| b.shown().listed);
    let m = &mut b.p.ui.shown;
    let expected = m.lib.inside(0);
    assert_eq!(expected.len(), 12);
    m.broken.push(expected[1]);
    m.leaving.push(expected[2]);
    let mut picked = vec![expected[5]];
    m.select_all(Shelf::Folder(0), &mut picked, 5);
    assert_eq!(picked, [expected[5], expected[0], expected[3], expected[4], expected[6]]);
    m.select_all(Shelf::Folder(0), &mut picked, m.list_limit());
    assert_eq!(picked.len(), 10);
    assert!(!picked.contains(&expected[1]) && !picked.contains(&expected[2]));
    let mut all = Vec::new();
    m.select_all(Shelf::Genre(0), &mut all, m.list_limit());
    assert_eq!(all.len(), 10);
    use ft_library::find::Hit;
    m.found = vec![Hit::Album(0), Hit::Song(expected[1]), Hit::Song(expected[4]), Hit::Song(expected[3])];
    let mut found = Vec::new();
    m.select_all(Shelf::Found, &mut found, m.list_limit());
    assert_eq!(found, [expected[4], expected[3]]);
    let mut albums = Vec::new();
    m.select_all(Shelf::Albums, &mut albums, m.list_limit());
    assert_eq!(albums.len(), 10);
}
#[test]
fn a_file_on_its_way_out_cannot_be_queued_again() {
    let mut b = Bench::ready(music(1, 3, 60_000));
    b.until("lists", |b| b.shown().listed);
    let [a, gone, c] = ["Song 0-1", "Song 0-2", "Song 0-3"].map(|s| id(&b, s));
    let (path, _) = b.shown().file_of(gone);
    let row = b.shown().find(Shelf::Songs, Kind::Song(gone)).unwrap();
    assert_eq!(b.shown().song_of(&path, "/", None), Some(gone));
    // No worker step between the edit and the requests from the tape and the other pages.
    let send = |b: &mut Bench, intent| {
        b.view().unwrap().wishes.push(intent);
        b.fake.wakes[MAIN].store(true, Relaxed);
        b.main();
    };
    send(&mut b, Intent::Throw(gone));
    assert!(b.shown().leaving.contains(&gone));
    assert_eq!(b.shown().song_of(&path, "/", None), None);
    assert!(b.shown().row(Shelf::Songs, row).unwrap().broken);
    let remains = ["Song 0-1", "Song 0-3"];
    send(&mut b, Intent::PlayPicked(vec![gone, c, u32::MAX, a]));
    assert_eq!(b.title(), "Song 0-3");
    assert_eq!(titles(&b, Shelf::Queue), ["Song 0-3", "Song 0-1"]);
    send(&mut b, Intent::PlayPicked(vec![gone, u32::MAX]));
    assert_eq!(titles(&b, Shelf::Queue), ["Song 0-3", "Song 0-1"]);
    send(&mut b, Intent::PlaySide(vec![gone, a, c], 2));
    assert_eq!(b.title(), "Song 0-3");
    assert_eq!(titles(&b, Shelf::Queue), remains);
    for i in [
        Intent::Relist(vec![a, gone, c]),
        Intent::Push(gone, true),
        Intent::Append(Shelf::Songs, row),
        Intent::Play(Shelf::Songs, row),
        Intent::PlaySide(vec![gone, a, c], 0),
    ] {
        send(&mut b, i);
        assert_eq!(b.title(), "Song 0-3");
        assert_eq!(titles(&b, Shelf::Queue), remains);
    }
    send(&mut b, Intent::PlayAll(Shelf::Songs, false));
    assert_eq!(titles(&b, Shelf::Queue), remains);
    send(&mut b, Intent::Play(Shelf::Songs, 2));
    assert_eq!(b.title(), "Song 0-3");
    assert_eq!(titles(&b, Shelf::Queue), remains);
    b.until("the song has gone", |b| b.shown().lib.len() == 2);
    assert_eq!(b.shown().song_of(&path, "/", None), None);
    assert_eq!(titles(&b, Shelf::Queue), remains);
}
#[test]
fn a_song_goes_into_the_tin_while_it_plays() {
    let m = music(2, 3, 60_000);
    m.put("/Music/Album 001/02 Song 1-2.lrc", *b"[00:01.00]words");
    let mut b = Bench::ready(m);
    b.until("lists", |b| b.shown().listed);
    let folder = b.shown().lib.song(id(&b, "Song 1-2")).folder;
    b.wish(Intent::Play(Shelf::Folder(folder), 1));
    b.wish(Intent::NewList("a".into(), true));
    let song = id(&b, "Song 1-2");
    b.wish(Intent::Star(song, true));
    b.run(1_000);
    let files = |b: &Bench| b.fake.mem.paths().into_iter().filter(|p| p.contains("1-2")).count();
    assert_eq!((b.title().as_str(), files(&b)), ("Song 1-2", 2));
    b.wish(Intent::Throw(song));
    assert_eq!(b.title(), "Song 1-3", "the next one first");
    assert_eq!(titles(&b, Shelf::Folder(folder)), ["Song 1-1", "Song 1-3"], "at once");
    b.until("the card", |b| b.shown().lib.len() == 5);
    assert_eq!((files(&b), b.shown().stars.len(), b.shown().rows(Shelf::Queue)), (0, 0, 2));
    assert!(b.loud && b.shown().note().is_none());
    calm(&mut b);
    let tin = ft_drawer::store::list(&*b.fake.mem, "Trash").unwrap();
    assert_eq!((tin.len(), &*tin[0].song.title), (1, "Song 1-2"));
    // the list keeps a line for it, and everything is as before when it is back
    let mut b = again(b);
    assert_eq!(titles(&b, Shelf::List(0)), ["Song 1-1", "Song 1-3"]);
    ft_drawer::store::restore(&*b.fake.mem, &tin[0]).unwrap();
    b.wish(Intent::Look);
    b.until("it is back", |b| b.shown().lib.len() == 6 && b.shown().lists.all[0].songs.len() == 3);
    assert_eq!((files(&b), b.shown().stars.len()), (2, 1));
    assert_eq!(titles(&b, Shelf::List(0)), ["Song 1-1", "Song 1-2", "Song 1-3"]);
}
#[test]
fn a_file_gets_another_name() {
    for playing in [false, true] {
        let m = music(2, 3, 60_000);
        m.put("/Music/Album 001/02 Song 1-2.lrc", *b"[00:01.00]words");
        let mut b = Bench::ready(m);
        b.until("lists", |b| b.shown().listed);
        let song = id(&b, "Song 1-2");
        b.wish(Intent::PlayAll(Shelf::Album(b.shown().lib.song(song).album), false));
        b.wish(Intent::NewList("a".into(), true));
        b.wish(Intent::Star(song, true));
        if playing {
            b.wish(Intent::Next);
        }
        b.run(12_000);
        let before = b.shown().now();
        let (ms, title) = (before.ms, before.title.to_string());
        assert!(!b.shown().free(song, "01 Song 1-1") && !b.shown().free(song, "a/b") && b.shown().free(song, "x"));
        b.wish(Intent::Rename(song, "02 밤".into()));
        b.until("the card", |b| b.shown().lib.by_path("/Music/Album 001/02 밤.au").is_some());
        b.until("sound", |b| b.loud);
        calm(&mut b);
        let now = b.shown().now();
        assert_eq!(now.title, if playing { "밤" } else { &*title });
        assert!(now.state == Playing::Yes && now.ms >= ms && now.ms < ms + 9_000, "{} {ms}", now.ms);
        let paths = b.fake.mem.paths();
        let there = |n: &str| paths.iter().any(|p| p.ends_with(n));
        assert!(there("/02 밤.au") && there("/02 밤.lrc") && !there("/02 Song 1-2.au") && !there("/02 Song 1-2.lrc"));
        assert!(text(&b, &format!("{LIST}a.m3u8")).contains("/02 밤.au\n"));
        let b = again(b);
        assert_eq!(titles(&b, Shelf::Stars), ["밤"]);
        assert_eq!(titles(&b, Shelf::List(0)), ["Song 1-1", "밤", "Song 1-3"]);
        assert_eq!(
            b.fake.opened.lock().unwrap().iter().filter(|p| p.ends_with(".au")).count(),
            2,
            "the present song and the next"
        );
    }
}
#[test]
fn a_rename_cannot_spend_the_last_star() {
    let mem = music(1, 2, 20_000);
    let old = "/Music/Album 000/01 Song 0-1.au";
    let new = "/Music/Album 000/new.au";
    let mut marks = ft_library::Marks::default();
    for n in 1..ft_library::marks::MOST as u64 {
        marks.star(n, true);
    }
    marks.star(ft_library::mark(old), true);
    mem.make_dir("/3ds").unwrap();
    mem.make_dir("/3ds/Fliptune").unwrap();
    marks.save(&mem).unwrap();
    let mut b = Bench::ready(mem);
    b.until("lists", |b| b.shown().listed);
    let song = id(&b, "Song 0-1");
    b.wish(Intent::Rename(song, "new".into()));
    b.until("rename refused", |b| b.shown().note() == Some(Note::NotDone));
    calm(&mut b);
    let mem = b.leave();
    let marks = ft_library::Marks::load(&*mem);
    assert_eq!(mem.size(new), Err(Error::Missing));
    assert!(mem.size(old).is_ok() && marks.starred(ft_library::mark(old)));
    assert_eq!(marks.stars().len(), ft_library::marks::MOST);
}

#[test]
fn only_the_size_of_the_letters() {
    let mut b = Bench::ready(music(1, 2, 60_000));
    b.until("lists", |b| b.shown().listed);
    let song = id(&b, "Song 0-1");
    b.wish(Intent::Star(song, true));
    b.wish(Intent::Rename(song, "01 SONG 0-1".into()));
    b.until("the card", |b| {
        b.shown()
            .lib
            .by_path("/music/album 000/01 song 0-1.au")
            .is_some_and(|i| b.shown().lib.song(i).title == "SONG 0-1")
    });
    calm(&mut b);
    assert!(b.fake.mem.paths().contains(&"/Music/Album 000/01 SONG 0-1.au".into()));
    let mut b = again(b);
    let song = b.shown().lib.by_path("/Music/Album 000/01 SONG 0-1.au").unwrap();
    assert_eq!(b.shown().row(Shelf::Stars, 0).map(|r| r.kind), Some(Kind::Song(song)));
    b.until("the new spelling", |b| titles(b, Shelf::Stars) == ["SONG 0-1"]);
}
#[test]
fn an_older_save_cannot_confirm_a_refused_queue() {
    let mut b = Bench::ready(music(1, 3, 60_000));
    b.until("lists", |b| b.shown().listed);
    calm(&mut b);
    let lists = (1..ft_library::lists::MOST).map(|i| List::made(&format!("list {i}"), vec![]));
    b.p.ui.shown.lists.all = lists.collect();
    b.wish(Intent::PlayAll(Shelf::Songs, false));
    b.run(1_000);
    b.until[WORKER] = b.fake.now.load(Relaxed) + 500_000;
    b.wish(Intent::NewList("earlier".into(), true));
    b.wish(Intent::Remove(2));
    let before = b.shown().saved_queue();
    b.wish(Intent::NewList("later".into(), true));
    assert_eq!(b.shown().note(), Some(Note::NotDone));
    calm(&mut b);
    assert!(b.fake.mem.size(&format!("{LIST}earlier.m3u8")).is_ok());
    assert_eq!(b.fake.mem.size(&format!("{LIST}later.m3u8")), Err(Error::Missing));
    assert_eq!(b.shown().saved_queue(), before);
}

#[test]
fn only_a_queue_written_to_the_card_confirms_the_save() {
    let mut b = Bench::ready(music(1, 3, 60_000));
    b.until("lists", |b| b.shown().listed);
    calm(&mut b);
    b.wish(Intent::NewList("first".into(), true));
    assert_eq!(b.shown().saved_queue(), 0);
    calm(&mut b);
    let saved = b.shown().saved_queue();
    assert_ne!(saved, 0);
    b.wish(Intent::NewList("empty".into(), false));
    calm(&mut b);
    assert_eq!(b.shown().saved_queue(), saved);
    b.fake.errors.store(u32::MAX, Relaxed);
    b.fake.full.store(true, Relaxed);
    b.wish(Intent::NewList("second".into(), true));
    b.until("card full", |b| b.shown().note() == Some(Note::CardFull));
    assert_eq!(b.shown().saved_queue(), saved);
}

#[test]
fn a_card_that_takes_nothing() {
    for full in [false, true] {
        let mut b = Bench::ready(music(1, 3, 60_000));
        b.until("lists", |b| b.shown().listed);
        calm(&mut b);
        b.run(70_000);
        while b.shown().note().is_some() {}
        b.fake.errors.store(u32::MAX, Relaxed);
        b.fake.full.store(full, Relaxed);
        let song = id(&b, "Song 0-2");
        let folder = b.shown().lib.song(song).folder;
        b.wish(Intent::NewList("a".into(), false));
        b.wish(Intent::Throw(song));
        assert_eq!((b.shown().rows(Shelf::Lists), b.shown().rows(Shelf::Folder(folder))), (1, 2));
        let what = if full { Note::CardFull } else { Note::CardLocked };
        b.until("a word", |b| b.shown().note() == Some(what.clone()));
        // what is shown is what is there
        b.until("back", |b| (b.shown().rows(Shelf::Lists), b.shown().rows(Shelf::Folder(folder))) == (0, 3));
        assert_eq!(b.shown().lib.len(), 3);
        b.fake.errors.store(0, Relaxed);
        b.wish(Intent::Throw(song));
        b.until("the card", |b| b.shown().lib.len() == 2);
    }
}
#[test]
fn nothing_is_lost_when_the_player_is_left_at_once() {
    let mut b = Bench::ready(music(2, 2, 60_000));
    b.until("lists", |b| b.shown().listed);
    b.wish(Intent::PlayAll(Shelf::Album(0), false));
    let (one, two) = (id(&b, "Song 0-2"), id(&b, "Song 1-1"));
    b.wish(Intent::Star(two, true));
    for i in [Intent::NewList("a".into(), true), Intent::Throw(one), Intent::Rename(two, "x".into())] {
        b.view().unwrap().wishes.push(i);
    }
    b.fake.wakes[MAIN].store(true, Relaxed);
    b.main();
    let mut b = Bench::ready(b.leave());
    b.until("lists", |b| {
        b.shown().listed && b.shown().lib.len() == 3 && b.shown().lib.by_path("/Music/Album 001/x.au").is_some()
    });
    assert_eq!((titles(&b, Shelf::Stars), titles(&b, Shelf::Lists)), (vec!["x".into()], vec!["a".into()]));
    assert_eq!(b.shown().lists.all[0].lost, 1);
}
/// The card is pulled out after every single write, and read by the next start.
#[test]
fn a_cut_at_every_write() {
    let mut whole = 0;
    for cut in 1..200 {
        let m = music(1, 3, 20_000);
        m.put("/Music/Album 000/02 Song 0-2.lrc", *b"words");
        m.put("/Music/l.m3u", *b"Album 000/03 Song 0-3.au\n#x\n");
        let mut b = Bench::ready(m);
        b.until("lists", |b| b.shown().listed);
        calm(&mut b);
        let (one, two) = (id(&b, "Song 0-2"), id(&b, "Song 0-1"));
        b.wish(Intent::Star(two, true));
        // The rename must preserve a saved star. Its first write may wait a minute.
        b.run(70_000);
        assert!(ft_library::Marks::load(&*b.fake.mem).starred(b.shown().lib.mark(two)), "before cut {cut}");
        b.wish(Intent::PlayAll(Shelf::Songs, false));
        b.wish(Intent::Toggle);
        b.fake.cut.store(cut, Relaxed);
        for i in [Intent::NewList("a".into(), true), Intent::ListAdd(0, vec![two]), Intent::Throw(one)] {
            b.wish(i);
        }
        b.wish(Intent::Rename(two, "01 x".into()));
        b.run(30_000);
        let done = b.fake.cut.swap(0, Relaxed) > 1;
        whole += done as u32;
        let mem = b.fake.mem.clone();
        drop(b);
        let mut b = Bench::ready(mem);
        calm(&mut b);
        let paths = b.fake.mem.paths();
        let there = |end: &str| paths.iter().filter(|p| p.ends_with(end) && p.starts_with("/Music")).count();
        let tin = ft_drawer::store::list(&*b.fake.mem, "Trash").unwrap();
        let song = tin.iter().filter(|n| n.from.ends_with(".au")).count();
        assert_eq!(there("Song 0-2.au") + song, 1, "{cut}");
        assert_eq!(there("Song 0-2.lrc"), 1 - song, "{cut}");
        assert_eq!((there("Song 0-1.au") + there("01 x.au"), there("Song 0-3.au")), (1, 1), "{cut}");
        assert_eq!(titles(&b, Shelf::Stars).len(), 1, "{cut}");
        assert_eq!(b.shown().lib.len(), 3 - song, "{cut}");
        // the old list, or the new one and the old one in the tin
        let old = there("/l.m3u") > 0 || tin.iter().any(|n| n.from == "/Music/l.m3u");
        let l = b.shown().lists.all.iter().find(|l| l.name == "l").unwrap();
        assert!(old && [1, 2].contains(&(l.songs.len() as u32 + l.lost)), "{cut} {l:?}");
        assert!(!done || (song, there("01 x.au"), there("/l.m3u8")) == (1, 1, 1), "{cut}");
        if done {
            break;
        }
    }
    assert_eq!(whole, 1);
}
/// Ten thousand things that fingers can do with lists and the queue, while songs come and go and get names. In the end the
/// card holds what the screens show.
#[test]
fn ten_thousand_changes() {
    let mut b = Bench::ready(music(5, 6, 20_000));
    b.until("lists", |b| b.shown().listed);
    b.wish(Intent::PlayAll(Shelf::Songs, false));
    let mut r = ft_base::Rng::new(9);
    // the lists as they have to be, by the paths of their songs
    let paths = |b: &Bench, l: &List| l.songs.iter().map(|&s| b.shown().lib.song(s).path()).collect::<Vec<_>>();
    let mut n = 0;
    for step in 0..10_000 {
        let songs = b.shown().lib.len() as u32;
        let lists = b.shown().lists.all.len() as u32;
        let any = |r: &mut ft_base::Rng, n: u32| r.below(n.max(1));
        let l = any(&mut r, lists);
        let rows = b.shown().rows(Shelf::List(l));
        let queue = b.shown().rows(Shelf::Queue);
        let i = match r.below(40) {
            0 if lists < 12 => Intent::NewList(["a", "B", "밤", "x:y"][r.below(4) as usize].into(), r.below(2) == 0),
            1 if lists > 4 => Intent::ListThrow(l),
            2 => Intent::ListName(l, ["a", "b", "낮", "?"][r.below(4) as usize].into()),
            3 if songs > 12 && r.below(9) == 0 => Intent::Throw(any(&mut r, songs)),
            4 if r.below(4) == 0 => {
                n += 1;
                Intent::Rename(any(&mut r, songs), format!("{n} 이름"))
            }
            5 => Intent::PlayAll(Shelf::List(l), r.below(2) == 0),
            6 => Intent::Shuffle(r.below(2) == 0),
            7 => Intent::Next,
            8 => Intent::Toggle,
            9..12 => Intent::Remove(any(&mut r, queue)),
            12..15 => Intent::Move(any(&mut r, queue), any(&mut r, queue)),
            15..18 => Intent::Push(any(&mut r, songs), r.below(3) > 0),
            18..20 => Intent::Append(Shelf::Songs, any(&mut r, songs)),
            20..26 => Intent::ListAdd(l, (0..r.below(4)).map(|_| r.below(songs)).collect()),
            26..32 => Intent::ListRemove(l, any(&mut r, rows)),
            _ => Intent::ListMove(l, any(&mut r, rows), any(&mut r, rows)),
        };
        b.view().unwrap().wishes.push(i);
        b.fake.wakes[MAIN].store(true, Relaxed);
        if r.below(8) == 0 {
            b.run(5 + 5 * r.below(100) as u64);
        }
        if step % 1_000 == 999 {
            calm(&mut b);
            let shown: Vec<_> =
                b.shown().lists.all.iter().map(|l| (l.name.clone(), l.path.clone(), paths(&b, l))).collect();
            let lib = b.shown().lib.clone();
            let mut card = ft_library::Lists::default();
            while !card.step(&*b.fake.mem, &lib).unwrap() {}
            let mut card: Vec<_> = card.all.iter().map(|l| (l.name.clone(), l.path.clone(), paths(&b, l))).collect();
            let mut shown = shown;
            (card.sort(), shown.sort());
            assert_eq!(shown, card, "{step}");
            let files = |p: &&String| p.ends_with(".au") && p.starts_with("/Music");
            let mut there: Vec<_> = b.fake.mem.paths().iter().filter(files).cloned().collect();
            let mut known: Vec<_> = (0..lib.len() as u32).map(|i| lib.song(i).path()).collect();
            (there.sort(), known.sort());
            assert_eq!(there, known, "{step}");
            let kind = |i| b.shown().row(Shelf::Queue, i).unwrap().kind;
            assert!(
                (0..b.shown().rows(Shelf::Queue)).all(|i| matches!(kind(i), Kind::Song(s) if (s as usize) < lib.len()))
            );
        }
    }
    let tin = ft_drawer::store::list(&*b.fake.mem, "Trash").unwrap();
    assert_eq!(b.shown().lib.len() + tin.iter().filter(|n| n.path().ends_with(".au")).count(), 30, "no song is lost");
}

#[test]
fn saving_the_picked_queue_keeps_its_exact_order_across_a_restart() {
    let mut b = Bench::ready(music(2, 3, 60_000));
    b.until("lists", |b| b.shown().listed);
    let names = ["Song 1-3", "Song 0-2", "Song 1-1"];
    let picks = names.map(|name| id(&b, name));
    let extra = id(&b, "Song 0-3");
    b.wish(Intent::PlayAll(Shelf::Album(0), true));
    b.wish(Intent::Push(extra, true));
    b.wish(Intent::Repeat(2));
    b.wish(Intent::PlayPicked(picks.to_vec()));
    assert_eq!(b.title(), names[0]);
    assert_eq!(titles(&b, Shelf::Queue), names);
    assert!(!b.shown().shuffle());
    assert_eq!(b.shown().repeat(), 0);
    assert!(titles(&b, Shelf::Lists).is_empty());
    b.wish(Intent::NewList("고른 곡".into(), true));
    calm(&mut b);
    let mut b = again(b);
    assert_eq!(titles(&b, Shelf::List(list(&b, "고른 곡"))), names);
    assert_eq!(titles(&b, Shelf::Queue), names);
    b.wish(Intent::Next);
    assert_eq!(b.title(), names[1]);
}

#[test]
fn folder_album_uses_the_index_even_with_only_subfolders() {
    let mut b = Bench::ready(music(3, 2, 1000));
    let m = &mut b.p.ui.shown;
    assert!(matches!(m.row(Shelf::Folder(0), 0).unwrap().kind, Kind::Folder(_)));
    let ids = m.lib.inside(0);
    assert_eq!(ids.len(), 6);
    for &id in ids {
        assert_eq!(m.folder_album(0), m.find(Shelf::Albums, Kind::Song(id)));
        m.leaving.push(id);
    }
    assert_eq!(m.folder_album(0), None);
    assert_eq!(m.folder_album(u32::MAX), None);
}

fn view_with_location(b: &mut Bench, previous: &[u8]) -> ft_view::View {
    // Exercise the real view with the same model the console uses.
    let m = &mut b.p.ui.shown;
    m.settings.set(ft_view::Setting::Opening, 0);
    m.letters = true;
    m.groups = (0..ft_view::art::GROUPS.len() as u16).map(|g| (g, 1)).collect();
    let mut v = ft_view::View::new(Vec::new()).unwrap();
    v.restore(previous);
    for frame in 1..=5 {
        let i = Input { dt: 16, now: frame * 16, ..Input::default() };
        v.frame(m, &i, &mut vec![]);
    }
    v
}

#[test]
fn returning_to_the_same_folder_after_a_new_index() {
    for ms in [2500, 30_000] {
        check_folder_restart(ms);
    }
}
fn check_folder_restart(ms: usize) {
    let make = |dirs: &[&str]| {
        let mem = Mem::new();
        for d in dirs {
            mem.put(&format!("/Music/{d}/01 Song.au"), song(ms));
        }
        Bench::ready(mem)
    };
    let mut before = make(&["Middle", "Zulu"]);
    let path = "/Music/Middle/01 Song.au";
    let old = before.shown().lib.by_path(path).unwrap();
    let folder = before.shown().lib.song(old).folder;
    // v1 place saved by earlier releases, at the first song after the up row.
    let mut w = ft_base::Wr::new();
    w.u8(1).u8(1).u8(3).u32(folder + 1).u32(1).u32(0).u32(0);
    w.u32(0).u32(0).u32(0).u8(0).u8(0).u8(255).str("").u8(1);
    let view = view_with_location(&mut before, &w.data);
    assert_eq!(view.lifted(), Some(old));
    let saved = view.save();
    // Another folder sorts into the old slot. Both files have identical names.
    let mut after = make(&["Alpha", "Middle", "Zulu"]);
    let wanted = after.shown().lib.by_path(path).unwrap();
    assert_ne!(after.shown().lib.song(wanted).folder, folder);
    let restored = view_with_location(&mut after, &saved);
    assert_eq!(restored.lifted(), Some(wanted), "the saved folder changed");
    // Missing directories must return to the root, not an unrelated sibling.
    let mut gone = make(&["Alpha", "Zulu"]);
    let fallback = view_with_location(&mut gone, &saved);
    assert_eq!(fallback.lifted(), None);
    assert_eq!(&fallback.save()[3..7], &1_u32.to_le_bytes());
}

#[test]
fn a_song_with_an_identical_caption_keeps_its_path_after_a_restart() {
    fn with(dirs: &[&str]) -> Bench {
        let m = Mem::new();
        for d in dirs {
            // Same displayed title and artist, different recordings. An exact
            // duplicate deliberately appears only in Folders.
            let length = 20_000 + (d.as_bytes()[0] as usize - b'A' as usize) * 500;
            m.put(&format!("/Music/{d}/01 Song.au"), song(length));
        }
        Bench::ready(m)
    }
    let path = "/Music/Tango/01 Song.au";
    let mut first = with(&["Tango", "Zulu"]);
    let id = first.shown().lib.by_path(path).unwrap();
    let row = first.shown().find(Shelf::Songs, Kind::Song(id)).unwrap();
    let mut old = ft_base::Wr::new();
    old.u8(1).u8(1).u8(1).u32(0).u32(row).u32(0).u32(0);
    old.u32(0).u32(0).u32(0).u8(0).u8(0).u8(255).str("");
    let saved = view_with_location(&mut first, &old.data).save();
    let mut after = with(&["Alpha", "Tango", "Zulu"]);
    let wanted = after.shown().lib.by_path(path).unwrap();
    let actual = after.shown().find(Shelf::Songs, Kind::Song(wanted)).unwrap();
    assert_ne!(actual, row);
    let caption = |at| {
        let r = after.shown().row(Shelf::Songs, at).unwrap();
        (r.name, r.note)
    };
    assert_eq!(caption(actual), caption(row));
    let mut restored = view_with_location(&mut after, &saved);
    assert_eq!(restored.lifted(), Some(wanted));
    let mut actions = vec![];
    restored.frame(after.shown(), &Input { now: 120, dt: 40, keys: Keys::A, ..Input::default() }, &mut actions);
    let at = actions
        .iter()
        .find_map(|intent| if let Intent::Play(Shelf::Songs, i) = intent { Some(*i) } else { None })
        .unwrap();
    assert_eq!(after.shown().row(Shelf::Songs, at).unwrap().kind, Kind::Song(wanted));
}

#[test]
fn a_long_playlist_survives_loading_the_song_index_before_the_lists() {
    let mut b = Bench::ready(music(1, 3, 60_000));
    b.until("lists", |b| b.shown().listed);
    b.wish(Intent::NewList("Long".into(), false));
    let songs = (0..2500u32).map(|i| i % 3).collect();
    b.wish(Intent::ListAdd(0, songs));
    calm(&mut b);
    let mut b = again(b);
    assert_eq!(b.shown().rows(Shelf::List(0)), 2500);
    b.wish(Intent::Play(Shelf::List(0), 1712));
    b.run(3000);
    let now = b.shown().player.queue.now();
    let before = titles(&b, Shelf::Queue);
    assert_eq!(before.len(), 2500);
    assert_eq!(b.shown().player.queue.now_row(), Some(1712));
    let b = again(b);
    assert_eq!(b.shown().player.queue.len(), 2500);
    assert_eq!(b.shown().player.queue.now(), now);
    assert_eq!(b.shown().player.queue.now_row(), Some(1712));
    assert_eq!(titles(&b, Shelf::Queue), before);
    assert!(b.shown().now().ms > 1000);
}

fn long_list_card(mixed: bool, pushed: bool) -> Bench {
    let mut b = Bench::ready(music(1, 5, 60_000));
    b.until("lists", |b| b.shown().listed);
    for name in ["A", "Z"] {
        b.wish(Intent::NewList(name.into(), false));
        let songs = (0..5_000u32).map(|i| (i / 2 + i / 5 + i % 7) % 4).collect();
        b.wish(Intent::ListAdd(list(&b, name), songs));
        calm(&mut b);
    }
    let mut b = again(b);
    b.wish(Intent::Shuffle(mixed));
    b.wish(Intent::Play(Shelf::List(list(&b, "Z")), 3271));
    if pushed {
        b.wish(Intent::Push(4, true));
        b.wish(Intent::Next);
        b.wish(Intent::Push(1, true));
    }
    b.run(2100);
    b
}

#[test]
fn a_referenced_list_is_not_shortened_when_closing_before_the_other_lists_arrive() {
    for mixed in [false, true] {
        for pushed in [false, true] {
            let b = long_list_card(mixed, pushed);
            let q = &b.shown().player.queue;
            let before = (q.now(), q.next(), q.now_row(), q.shuffle(), titles(&b, Shelf::Queue));
            let mut b = Bench::on(b.leave());
            b.until("first index", |b| b.shown().loaded);
            assert!(!b.shown().listed);
            let q = &b.shown().player.queue;
            assert_eq!(q.len(), before.4.len());
            assert_eq!((q.now(), q.next(), q.now_row(), q.shuffle()), (before.0, before.1, before.2, before.3));
            let b = again(b);
            let q = &b.shown().player.queue;
            assert_eq!(q.len(), before.4.len());
            assert_eq!((q.now(), q.next(), q.now_row(), q.shuffle()), (before.0, before.1, before.2, before.3));
            assert!(titles(&b, Shelf::Queue) == before.4);
            assert_eq!(titles(&b, Shelf::Lists), ["A", "Z"]);
            assert!(b.shown().resume_list.is_none());
        }
    }
}

#[test]
fn a_referenced_list_also_restores_after_a_complete_index_rebuild() {
    for mixed in [false, true] {
        let b = long_list_card(mixed, mixed);
        let q = &b.shown().player.queue;
        let before = (q.now(), q.next(), q.now_row(), q.shuffle(), titles(&b, Shelf::Queue));
        let card = b.leave();
        card.remove("/3ds/Fliptune/library.ftl").unwrap();
        let mut b = Bench::ready(card);
        b.until("lists", |b| b.shown().listed);
        let q = &b.shown().player.queue;
        assert_eq!(q.len(), before.4.len());
        assert_eq!((q.now(), q.next(), q.now_row(), q.shuffle()), (before.0, before.1, before.2, before.3));
        assert!(titles(&b, Shelf::Queue) == before.4);
        assert!(b.shown().now().ms > 1_000);
    }
}

#[test]
fn a_referenced_list_that_went_away_keeps_the_current_song_and_position() {
    let b = long_list_card(false, false);
    let title = b.title();
    let path = b.shown().lists.all[1].path.clone();
    let card = b.leave();
    card.remove(&path).unwrap();
    let mut b = Bench::ready(card);
    b.until("lists", |b| b.shown().listed);
    assert_eq!(b.title(), title);
    assert!(b.shown().now().ms > 1_000);
    assert_eq!(b.shown().player.queue.len(), 1);
    assert_eq!(titles(&b, Shelf::Lists), ["A"]);
}

#[test]
fn a_referenced_list_with_a_new_length_keeps_the_nearest_duplicate() {
    let b = long_list_card(false, false);
    let title = b.title();
    let path = b.shown().lists.all[1].path.clone();
    let card = b.leave();
    let mut data = card.read(&path, 2 << 20).unwrap();
    while data.ends_with(b"\n") {
        data.pop();
    }
    data.truncate(data.iter().rposition(|&c| c == b'\n').unwrap() + 1);
    card.put(&path, data);
    let mut b = Bench::ready(card);
    b.until("lists", |b| b.shown().listed);
    assert_eq!(b.shown().player.queue.len(), 4999);
    assert_eq!(b.title(), title);
    assert_eq!(b.shown().player.queue.now_row(), Some(3271));
}

#[test]
fn a_referenced_list_follows_its_confirmed_rename() {
    let mut b = long_list_card(false, false);
    let row = b.shown().player.queue.now_row();
    let old = b.shown().player.queue.origin();
    b.wish(Intent::ListName(list(&b, "Z"), "Renamed".into()));
    calm(&mut b);
    assert_ne!(b.shown().player.queue.origin(), old);
    let b = again(b);
    assert_eq!(titles(&b, Shelf::Lists), ["A", "Renamed"]);
    assert_eq!(b.shown().player.queue.len(), 5_000);
    assert_eq!(b.shown().player.queue.now_row(), row);
}

#[test]
fn leaving_during_a_playlist_rename_still_restores_the_entire_round() {
    for delay in [0, 20, 100, 250, 400] {
        let mut b = long_list_card(false, false);
        let row = b.shown().player.queue.now_row();
        b.wish(Intent::ListName(list(&b, "Z"), "Zed".into()));
        b.run(delay);
        let b = again(b);
        assert_eq!(b.shown().player.queue.len(), 5_000, "delay {delay}, {:?}", titles(&b, Shelf::Lists));
        assert_eq!(b.shown().player.queue.now_row(), row);
    }
}

#[test]
fn the_last_save_follows_the_path_the_card_accepted_in_both_views() {
    let mut b = long_list_card(true, true);
    let index = list(&b, "Z");
    let prior = b.shown().lists.all[index as usize].mark;
    let row = 3271;
    let id = b.shown().lists.all[index as usize].songs[row];
    let mut w = ft_base::Wr::new();
    w.u8(1).u8(1).u8(4).u32(index + 1).u32(row as u32).u32(row as u32 - 2).u32(0);
    w.u32(0).u32(0).u32(0).u8(0).u8(0).u8(255).str("이전 검색").u8(1);
    w.u8(1).u8(0).u8(6).u64(prior).u8(1).u64(b.shown().lib.mark(id));
    let v = view_with_location(&mut b, &w.data);
    assert_eq!(v.lifted(), Some(id));
    b.view().unwrap().restore(&v.save());
    let other = format!("{LIST}taken.m3u8");
    b.fake.mem.put(&other, *b"#PLAYLIST:Other\n");
    let before = titles(&b, Shelf::Queue);
    b.wish(Intent::ListName(index, "taken".into()));
    let card = b.leave();
    assert_eq!(card.read(&other, 100).unwrap(), b"#PLAYLIST:Other\n");
    let saved = crate::state::State::load(&*card).0.place;
    let mut next = Bench::ready(card);
    next.until("lists", |b| b.shown().listed);
    let actual = list(&next, "taken");
    let v = view_with_location(&mut next, &saved);
    assert_eq!(v.lifted(), Some(id));
    assert_eq!(&v.save()[3..7], &(actual + 1).to_le_bytes());
    assert_eq!(&v.save()[7..11], &(row as u32).to_le_bytes());
    assert!(titles(&next, Shelf::Queue) == before);
    assert!(next.shown().player.queue.shuffle());
}

#[test]
fn folder_rows_and_play_all_keep_their_own_scope_on_restart() {
    let m = Mem::new();
    for i in 0..2060 {
        m.put(&format!("/Music/mixed/{i:04}.au"), if matches!(i, 1712 | 0) { song(10_000) } else { small() });
    }
    m.put("/Music/mixed/sub/child.au", small());
    m.put("/Music/other.au", small());
    let mut b = Bench::ready(m);
    b.until("lists", |b| b.shown().listed);
    let folder = b.shown().lib.folder_by_mark(ft_library::mark("/Music/mixed")).unwrap();
    let shelf = Shelf::Folder(folder);
    let parent = b.shown().lib.folder(folder).parent.unwrap();
    assert_eq!(b.shown().rows(shelf), 2061);
    let (children, start, scope) = b.shown().play(Shelf::Folder(parent), 0);
    assert_eq!(children.len(), 2061);
    assert_eq!(start, 0);
    assert_eq!((children, scope), b.shown().all(shelf));
    b.wish(Intent::Play(shelf, 1713));
    b.run(900);
    assert_eq!(b.shown().player.queue.len(), 2060);
    assert_eq!(b.shown().player.queue.now_row(), Some(1712));
    let before = titles(&b, Shelf::Queue);
    let mut b = again(b);
    assert_eq!(b.shown().player.queue.len(), 2060);
    assert_eq!(b.shown().player.queue.now_row(), Some(1712));
    assert_eq!(titles(&b, Shelf::Queue), before);
    b.wish(Intent::PlayAll(shelf, false));
    b.run(900);
    assert_eq!(b.shown().player.queue.len(), 2061);
    let all = titles(&b, Shelf::Queue);
    let b = again(b);
    assert_eq!(titles(&b, Shelf::Queue), all);
}

#[test]
fn playing_all_albums_preserves_the_displayed_order() {
    use crate::model::Real;
    use ft_play::Queue;

    let m = Mem::new();
    for i in 0..2060 {
        let folder = if i % 2 == 0 { "a" } else { "b" };
        m.put(&format!("/Music/{folder}/Song {i:04}.au"), small());
    }
    let b = Bench::ready(m);
    let names = Real(b.shown());
    let (albums, from) = b.shown().all(Shelf::Albums);
    let expected: Vec<_> =
        (0..b.shown().lib.albums() as u32).flat_map(|i| b.shown().lib.album(i).songs.iter().copied()).collect();
    assert_eq!(albums.len(), 2060);
    assert_eq!(albums, expected);
    assert!(albums != b.shown().lib.songs());
    for mixed in [false, true] {
        let mut q = Queue::new(1234);
        q.set_shuffle(mixed);
        q.start(albums.clone(), 1731, from);
        let mut data = Vec::new();
        q.save(&names, &mut data);
        let after = Queue::load(&data, &names).unwrap();
        assert_eq!(after.len(), q.len());
        assert_eq!(after.now_row(), q.now_row());
        assert!((0..q.len()).all(|k| q.row(k) == after.row(k)));
    }
}

#[test]
fn a_playlist_played_from_its_parent_remains_the_same_queue() {
    let mut b = long_list_card(false, false);
    let i = list(&b, "Z");
    let expected = b.shown().all(Shelf::List(i));
    assert_eq!(expected.0.len(), 5000);
    let (songs, at, origin) = b.shown().play(Shelf::Lists, i);
    assert_eq!(at, 0);
    assert_eq!((songs, origin), expected);
    b.wish(Intent::Play(Shelf::Lists, i));
    b.run(900);
    let before = titles(&b, Shelf::Queue);
    assert_eq!(before.len(), 5000);
    let b = again(b);
    assert_eq!(b.shown().player.queue.len(), 5000);
    assert_eq!(titles(&b, Shelf::Queue), before);
}
