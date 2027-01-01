// SPDX-License-Identifier: MIT
//! The library as a whole: what the scan makes of a card, and that it comes back from the index file.
use crate::fake::{card, finish, library, reader, scan, Card, Tag};
use crate::table::{ASK, NONE, UNREAD};
use crate::{find::Hit, mark, renumber, Finder, Library, Load, Scan, Sorted, Store};
use ft_base::{Error, Files, Mem, Mortal, Res, Rng};
use ft_text::{order::Readings, Order};
use std::cmp::Ordering;
use std::sync::Arc;

thread_local! { static STEPS: std::cell::RefCell<Vec<i32>> = const { std::cell::RefCell::new(vec![]) } }
/// Cycles that a step of computing thinks it took
pub fn note(cycles: i32) {
    STEPS.with_borrow_mut(|s| s.push(cycles));
}
fn steps() -> Vec<i32> {
    STEPS.take()
}

fn tag<'a>(title: &'a str, artist: &'a str, album: &'a str, track: u16) -> Tag<'a> {
    Tag { title, artist, album, track, ..Tag::default() }
}
pub fn empty() -> Arc<Library> {
    Arc::new(Library::empty())
}
#[test]
fn pc_music_only_when_requested() {
    let song = "/3ds/Fliptune/music/Album/test.mp3";
    let c = Card::new(&[
        (song, Tag::default()),
        ("/3ds/Other/music/no.mp3", Tag::default()),
        ("/3ds/Fliptune/.link-trash/old.mp3", Tag::default()),
        ("/3ds/Fliptune/Drawer/no.mp3", Tag::default()),
        ("/3ds/Fliptune/no.mp3", Tag::default()),
        ("/3ds/Fliptune/video/film.avi", Tag::default()),
    ]);
    assert_eq!(scan(&c, &empty()).len(), 0);
    let lib = finish(Scan::with(empty(), reader()).with_link(), &c).unwrap();
    assert_eq!(lib.len(), 1);
    assert_eq!(lib.song(0).path(), song);
    assert_eq!(lib.films.len(), 1);
}
/// Voices recorded with the DSi edition do not come between the songs, but its mixtapes are lists.
#[test]
fn the_drawer_of_the_dsi_edition() {
    let c = Card::new(&[
        ("/Drawer/2025-02/0226-1330.wav", Tag::default()),
        ("/Music/Drawer/a.mp3", Tag::default()),
        ("/a.mp3", Tag::default()),
    ]);
    c.mem.put("/drawer/Mixtapes/For you.m3u8", b"/a.mp3\n".to_vec());
    let lib = scan(&c, &empty());
    let mut paths: Vec<_> = (0..lib.len() as u32).map(|i| lib.song(i).path()).collect();
    paths.sort();
    assert_eq!(paths, ["/Music/Drawer/a.mp3", "/a.mp3"]);
    assert_eq!(lib.lists().count(), 1);
}
fn titles<'a>(lib: &'a Library, ids: &[u32]) -> Vec<&'a str> {
    ids.iter().map(|&i| lib.song(i).title).collect()
}
/// `album / artist: songs`, one line for each album
fn albums(lib: &Library) -> Vec<String> {
    let line = |i| {
        let a = lib.album(i);
        format!("{} / {}: {}", a.name, a.artist, titles(lib, a.songs).join(" "))
    };
    (0..lib.albums() as u32).map(line).collect()
}
fn artists(lib: &Library) -> Vec<String> {
    let line = |i| {
        let a = lib.artist(i);
        let albums: Vec<_> = a.albums.iter().map(|&i| lib.album(i).name).collect();
        format!("{}: {} ({})", a.name, titles(lib, a.songs).join(" "), albums.join(", "))
    };
    (0..lib.artists() as u32).map(line).collect()
}
fn order_of(lib: &Library) -> Order {
    lib.order().map_or_else(Order::default, |n| Order::new(n, Readings::None))
}
fn by_name(order: &Order, a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (vec![], vec![]);
    order.key(a, &mut x);
    order.key(b, &mut y);
    x.cmp(&y)
}
/// Everything that must be true of every library.
pub fn verify(lib: &Library) {
    // that of an older program is not checked, and has no places to jump to
    let known = lib.order().is_some() || lib.is_empty();
    let order = order_of(lib);
    let n = lib.len() as u32;
    let all = |v: &[u32]| {
        let mut v = v.to_vec();
        v.sort();
        assert!(v.iter().copied().eq(0..n));
    };
    // who is missing in a list is a sound, or the same song is there
    let once = |v: &[u32], twin: &dyn Fn(u32, u32) -> bool| {
        let mut there = vec![false; n as usize];
        v.iter().for_each(|&i| assert!(!std::mem::replace(&mut there[i as usize], true)));
        for i in (0..n).filter(|&i| !there[i as usize]) {
            let s = lib.song(i);
            let like = |&o: &u32| {
                let o = lib.song(o);
                let who = |s: &crate::Song| [s.title, s.artist].map(ft_text::fold::fold);
                who(&s) == who(&o) && s.ms.abs_diff(o.ms) < 1_000 && twin(i, o.id)
            };
            let sound = (s.album, s.performer) == (NONE as u32, NONE as u32);
            assert!(sound || v.iter().any(like), "{}", s.path());
        }
    };
    let listed = |i: u32| lib.row(i).is_some();
    once(lib.songs(), &|_, _| true);
    let mut seen = vec![];
    for i in 0..lib.albums() as u32 {
        let a = lib.album(i);
        assert!(!a.name.is_empty() && !a.songs.is_empty());
        assert_eq!(a.ms, a.songs.iter().map(|&s| lib.song(s).ms).sum::<u32>());
        assert_eq!(lib.album_by_mark(a.mark), Some(i));
        for w in a.songs.windows(2) {
            let key = |i| {
                let s = lib.song(i);
                (s.disc.max(1), s.track.wrapping_sub(1), i)
            };
            assert!(key(w[0]) < key(w[1]));
        }
        for &s in a.songs {
            assert_eq!(lib.song(s).album, i);
            let p = lib.artist(lib.song(s).performer).name;
            assert!(a.artist == p || a.artist.is_empty());
        }
        seen.extend_from_slice(a.songs);
    }
    once(&seen, &|a, b| lib.song(a).album == lib.song(b).album);
    let mut songs = vec![0; n as usize];
    for i in 0..lib.artists() as u32 {
        let a = lib.artist(i);
        assert_eq!(lib.artist_by_mark(a.mark), Some(i));
        assert!(!a.name.is_empty() || i + 1 == lib.artists() as u32);
        let mut want: Vec<u32> = a.albums.iter().flat_map(|&al| lib.album(al).songs.to_vec()).collect();
        want.retain(|&s| {
            let own = lib.names[..].get(lib.songs[s as usize].artist as usize).is_some_and(|n| n.artist as u32 == i);
            lib.song(s).performer == i || own
        });
        // each song once, and nobody without any
        let who = |s: u32| [lib.song(s).title, lib.song(s).artist].map(ft_text::fold::fold);
        let there: Vec<_> = a.songs.iter().map(|&s| (who(s), lib.song(s).ms)).collect();
        assert!(!a.songs.is_empty() && a.songs.iter().all(|s| want.contains(s)));
        let like = |s: u32| there.iter().any(|(w, ms)| *w == who(s) && ms.abs_diff(lib.song(s).ms) < 1_000);
        assert!(want.iter().all(|&s| a.songs.contains(&s) || like(s)), "{}", a.name);
        want.retain(|s| a.songs.contains(s));
        assert_eq!(a.songs, want);
        a.songs.iter().for_each(|&s| songs[s as usize] += 1);
        let years: Vec<_> = a.albums.iter().map(|&a| lib.album(a).year.wrapping_sub(1)).collect();
        assert!(years.is_sorted());
    }
    assert!(songs.iter().zip(0..).all(|(&n, i)| if listed(i) { n == 1 || n == 2 } else { n < 2 }));
    let mut seen = vec![0; n as usize];
    for i in 0..lib.genres() as u32 {
        let g = lib.genre(i);
        assert_eq!(lib.genre_by_mark(g.mark), Some(i));
        assert!(!g.name.is_empty() || i + 1 == lib.genres() as u32);
        assert!(!g.albums.is_empty() && g.albums.is_sorted_by(|a, b| a < b));
        let mut want: Vec<u32> = g.albums.iter().flat_map(|&al| lib.album(al).songs.to_vec()).collect();
        want.retain(|&s| lib.song(s).genres.contains(&i));
        assert!(g.songs.iter().all(|s| want.contains(s)));
        let like = |s: u32| g.songs.iter().any(|&o| lib.song(o).title == lib.song(s).title);
        assert!(want.iter().all(|&s| g.songs.contains(&s) || like(s)), "{}", g.name);
        want.retain(|s| g.songs.contains(s));
        assert_eq!(g.songs, want);
        g.songs.iter().for_each(|&s| seen[s as usize] += 1);
    }
    assert!((0..n).filter(|&i| listed(i)).all(|i| seen[i as usize] > 0 || lib.unasked() > 0));
    let mut seen = vec![];
    for i in 0..lib.folders() as u32 {
        let f = lib.folder(i);
        assert_eq!((lib.folder_by_mark(f.mark), f.parent.is_none()), (Some(i), i == 0));
        assert!(n == 0 || !f.songs.is_empty() || !f.folders.is_empty());
        let mut inside = f.songs.to_vec();
        for &k in f.folders {
            assert_eq!((lib.folder(k).parent, ft_base::files::folder(lib.folder(k).path)), (Some(i), f.path));
            inside.extend_from_slice(lib.inside(k));
        }
        assert_eq!(lib.inside(i), inside);
        let name = |i: &u32| ft_base::files::name(lib.folder(*i).path);
        assert!(!known || f.folders.is_sorted_by(|a, b| by_name(&order, name(a), name(b)).is_le()));
        assert!(!known || f.songs.is_sorted_by(|&a, &b| by_name(&order, lib.song(a).file, lib.song(b).file).is_le()));
        seen.extend_from_slice(f.songs);
    }
    all(&seen);
    for (row, &i) in lib.songs().iter().enumerate() {
        let s = lib.song(i);
        assert_eq!((lib.row(i), s.id, s.dir), (Some(row as u32), i, lib.folder(s.folder).path));
        let name = s.address();
        assert_eq!((lib.mark(i), lib.by_mark(mark(&name)), lib.by_path(&name)), (mark(&name), Some(i), Some(i)));
        assert!(if s.part.is_none() && s.piece == 0 { name == s.path() } else { name.starts_with(&(s.path() + "*")) });
        assert!(!s.title.is_empty() && !s.file.is_empty());
        let names = [s.title, s.artist, lib.album(s.album).name].map(ft_text::fold::fold);
        // without how they are read, which stands before them
        let [title, artist, album] = lib.folded(i).map(|s| s.rsplit(ft_text::READ).next().unwrap());
        assert_eq!((title, album), (&names[0][..], &names[2][..]));
        assert!(artist == names[1]);
    }
    let name = |list, i: u32| match list {
        Sorted::Songs => lib.song(lib.songs()[i as usize]).title,
        Sorted::Albums => lib.album(i).name,
        Sorted::Artists => lib.artist(i).name,
        Sorted::Genres => lib.genre(i).name,
    };
    for (list, len) in [
        (Sorted::Songs, lib.songs().len() as u32),
        (Sorted::Albums, lib.albums() as u32),
        (Sorted::Artists, lib.artists() as u32),
        (Sorted::Genres, lib.genres() as u32),
    ] {
        let mut heads = vec![];
        for i in 0..len {
            assert!(
                !known
                    || i == 0
                    || name(list, i).is_empty()
                    || by_name(&order, name(list, i - 1), name(list, i)).is_le()
            );
            let shelf = order.shelf(name(list, i));
            if known && heads.last().is_none_or(|h: &crate::Head| h.shelf != shelf) {
                heads.push(crate::Head { shelf, row: i });
            }
        }
        assert_eq!(lib.heads(list), heads);
    }
    assert_eq!((lib.by_mark(1), lib.by_path("/nowhere"), lib.album_by_mark(1)), (None, None, None));
}
/// Are all stored and all made lists the same?
pub fn same(a: &Library, b: &Library) -> bool {
    let lists = |l: &Library| {
        // `Library::empty` has not even the 0 at the beginning of `fold_at`
        let folds = &l.fold_at[l.fold_at.len().min(1)..];
        [
            &l.genre_songs,
            &l.genre_albums,
            &l.by_title,
            &l.album_songs,
            &l.artist_songs,
            &l.artist_albums,
            &l.kids,
            &l.by_mark,
            &l.ids,
            folds,
        ]
        .map(|v| v.to_vec())
    };
    let records = (&a.songs, &a.names, &a.dirs, &a.albums, &a.artists, &a.sides, &a.shelves)
        == (&b.songs, &b.names, &b.dirs, &b.albums, &b.artists, &b.sides, &b.shelves);
    records
        && (&a.films, &a.kinds, &a.genres) == (&b.films, &b.kinds, &b.genres)
        && lists(a) == lists(b)
        && (&a.text, &a.folds, &a.marks, &a.rows, &a.heads, a.beside)
            == (&b.text, &b.folds, &b.marks, &b.rows, &b.heads, b.beside)
}
pub fn store(files: &dyn Files, lib: &Arc<Library>) -> Res<usize> {
    let (mut s, mut steps) = (Store::new(lib.clone()), 1);
    while !s.step(files)? {
        steps += 1;
    }
    Ok(steps)
}
pub fn load(files: &dyn Files) -> Res<Library> {
    let mut l = Load::open(files)?;
    loop {
        if let Some(lib) = l.step()? {
            return Ok(lib);
        }
    }
}

#[test]
fn what_belongs_together() {
    let c = Card::new(&[
        // the same album name by two artists
        ("/m/a/1.mp3", tag("a1", "Queen", "Greatest Hits", 1)),
        ("/m/a/2.mp3", tag("a2", "queen", "Greatest hits", 2)),
        ("/m/b/1.mp3", tag("b1", "ABBA", "Greatest Hits", 1)),
        // both again in one folder, with numbers that collide
        ("/m/mix/1.mp3", tag("c1", "Queen", "Live", 1)),
        ("/m/mix/2.mp3", tag("c2", "Queen", "Live", 2)),
        ("/m/mix/3.mp3", tag("c3", "ABBA", "Live", 1)),
        ("/m/mix/4.mp3", tag("c4", "ABBA", "Live", 2)),
        // a compilation
        ("/m/ost/1.mp3", tag("d1", "아이유", "OST", 2)),
        ("/m/ost/2.mp3", tag("d2", "폴킴", "OST", 1)),
        ("/m/ost/3.mp3", tag("d3", "", "OST", 3)),
        // two discs in two folders, one says so in the name
        ("/m/set/CD1/1.mp3", tag("e1", "이문세", "전집", 1)),
        ("/m/set/CD2/1.mp3", tag("e2", "이문세", "전집", 1)),
        ("/m/set/3.mp3", tag("e3", "이문세", "전집 (Disc 3)", 1)),
        // an album artist that only some songs name
        ("/m/feat/1.mp3", Tag { by: "빅뱅", ..tag("f1", "빅뱅", "MADE", 1) }),
        ("/m/feat/2.mp3", tag("f2", "빅뱅 feat. 태양", "MADE", 2)),
        // no album at all
        ("/m/none/CD1/x.mp3", tag("g1", "너드", "", 0)),
        ("/m/none/CD2/a.mp3", tag("g2", "너드", "", 0)),
        ("/top.mp3", tag("h1", "", "", 0)),
    ]);
    let lib = scan(&c, &empty());
    verify(&lib);
    assert_eq!(
        albums(&lib),
        [
            "전집 / 이문세: e1 e2 e3",
            "Greatest Hits / ABBA: b1",
            "Greatest Hits / Queen: a1 a2",
            "Live / ABBA: c3 c4",
            "Live / Queen: c1 c2",
            "MADE / 빅뱅: f1 f2",
            "none / 너드: g1 g2",
            "OST / : d2 d1 d3",
            "SD / : h1",
        ]
    );
    assert_eq!(
        artists(&lib),
        [
            "너드: g1 g2 (none)",
            "빅뱅: f1 f2 (MADE)",
            "빅뱅 feat. 태양: f2 (MADE)",
            "아이유: d1 (OST)",
            "이문세: e1 e2 e3 (전집)",
            "폴킴: d2 (OST)",
            "ABBA: b1 c3 c4 (Greatest Hits, Live)",
            "Queen: a1 a2 c1 c2 (Greatest Hits, Live)",
            ": d3 h1 (OST, SD)",
        ]
    );
    let discs: Vec<_> = lib.album(0).songs.iter().map(|&i| lib.song(i).disc).collect();
    assert_eq!(discs, [1, 2, 3]);
}
#[test]
fn signs_are_names_too() {
    let c = Card::new(&[
        ("/a/1.mp3", tag("1", "Ed", "+", 1)),
        ("/a/2.mp3", tag("2", "Ed", "=", 1)),
        ("/a/3.mp3", tag("3", "!!!", "?", 1)),
        ("/a/4.mp3", tag("4", "???", "?", 1)),
    ]);
    let lib = scan(&c, &empty());
    verify(&lib);
    assert_eq!((lib.albums(), lib.artists()), (3, 3));
}
#[test]
fn songs_that_say_little() {
    let c = Card::new(&[
        ("/a/01 First.mp3", tag("", "", "", 0)),
        ("/a/02 Second.mp3", tag("", "", "", 0)),
        ("/a/10 Tenth.mp3", tag("", "", "", 0)),
        ("/b/아이유 - 팔레트.mp3", tag("", "", "", 0)),
        ("/b/IU - Palette.mp3", tag("Palette", "", "", 0)),
        ("/b/Love - Live.mp3", tag("Love - Live", "", "", 0)),
        ("/b/Love - Poem.mp3", tag("", "IU", "", 0)),
        ("/b/iu - blueming.mp3", tag("", "IU", "", 0)),
        ("/b/x.mp3", tag(" two\nlines ", "Unknown Artist", "알 수 없는 앨범 (2008-01-02 오후 3:00:00)", 0)),
        ("/b/broken.mp3", Tag::default()),
    ]);
    c.mem.put("/b/broken.mp3", "no sound");
    let lib = scan(&c, &empty());
    verify(&lib);
    let song = |path: &str| {
        let s = lib.song(lib.by_path(path).unwrap());
        (s.title, s.artist, s.track)
    };
    assert_eq!(song("/a/01 First.mp3"), ("First", "", 1));
    assert_eq!(song("/a/10 Tenth.mp3"), ("Tenth", "", 10));
    assert_eq!(song("/b/아이유 - 팔레트.mp3"), ("팔레트", "아이유", 0));
    assert_eq!(song("/b/IU - Palette.mp3"), ("Palette", "IU", 0));
    assert_eq!(song("/b/Love - Live.mp3"), ("Love - Live", "", 0));
    assert_eq!(song("/b/Love - Poem.mp3"), ("Love - Poem", "IU", 0));
    assert_eq!(song("/b/iu - blueming.mp3"), ("blueming", "IU", 0));
    assert_eq!(song("/b/x.mp3"), ("two lines", "", 0));
    assert_eq!(song("/b/broken.mp3"), ("broken", "", 0));
    let broken: Vec<_> = (0..lib.len() as u32).filter(|&i| lib.song(i).broken).map(|i| lib.song(i).file).collect();
    assert_eq!(broken, ["broken.mp3"]);
    assert_eq!(albums(&lib).len(), 2);
}
/// Files as somebody has collected them over the years.
#[test]
fn names_that_programs_have_made() {
    let none = Tag::default();
    let mut c = Card::new(&[
        ("/m/01. 봄_new_try.mp3", none),
        ("/m/Red Sky_new_try.mp3", none),
        ("/m/하나 - 02. 바람 소리_new_try.mp3", none),
        ("/m/Red Sky at_night.mp3", none),
        ("/m/page.net--The-Old-Mill-Live.mp3", none),
        ("/m/some_body - red_sky.mp3", none),
        ("/m/some-body_blue-sky.mp3", none),
        ("/m/03_-_두_사람_-_어느_날.mp3", none),
        ("/m/04_North_Wind_-_Red_Sky.mp3", none),
        ("/m/05 — North Wind — Blue Sky.mp3", none),
        ("/m/06_West_-_Sky.mp3", tag("Sky", "East", "", 0)),
        ("/m/03. 여름.mp3", tag("03. 여름", "", "", 0)),
        ("/m/x.mp3", tag("Winter [page.com]", "page.com", "www.page.com", 0)),
        ("/n/01 One.mp3", none),
    ]);
    let lib = scan(&c, &empty());
    verify(&lib);
    let song = |lib: &Library, path: &str| {
        let s = lib.song(lib.by_path(path).unwrap());
        format!("{}|{}|{}", s.track, s.artist, s.title)
    };
    for (path, want) in [
        ("/m/01. 봄_new_try.mp3", "1||봄"),
        ("/m/Red Sky_new_try.mp3", "0||Red Sky"),
        ("/m/하나 - 02. 바람 소리_new_try.mp3", "2|하나|바람 소리"),
        ("/m/Red Sky at_night.mp3", "0||Red Sky at_night"),
        ("/m/page.net--The-Old-Mill-Live.mp3", "0||The Old Mill Live"),
        ("/m/some_body - red_sky.mp3", "0|some body|red sky"),
        ("/m/some-body_blue-sky.mp3", "0|some body|blue sky"),
        ("/m/03_-_두_사람_-_어느_날.mp3", "3|두 사람|어느 날"),
        ("/m/04_North_Wind_-_Red_Sky.mp3", "4|North Wind|Red Sky"),
        ("/m/05 — North Wind — Blue Sky.mp3", "5|North Wind|Blue Sky"),
        ("/m/06_West_-_Sky.mp3", "6|East|Sky"),
        ("/m/03. 여름.mp3", "3||여름"),
        ("/m/x.mp3", "0||Winter"),
    ] {
        assert_eq!(song(&lib, path), want);
    }
    // songs that come later are read like those that are there
    c.mem.put("/m/Blue Sky_new_try.mp3", none.file());
    c.mem.put("/n/10 Ten.mp3", none.file());
    c.bad_folders.clear();
    let new = scan(&c, &lib);
    assert_eq!([song(&new, "/m/Blue Sky_new_try.mp3"), song(&new, "/n/10 Ten.mp3")], ["0||Blue Sky", "10||Ten"]);
}
/// The same song in several files stands once in each list; its folder shows what lies on the card.
#[test]
fn the_same_song_again() {
    let of = |title, track| tag(title, "Someone", "Red", track);
    let c = Card::new(&[
        ("/a/1.mp3", of("Sky", 1)),
        ("/a/2.mp3", of("Mill", 2)),
        ("/b/1.mp3", of("Sky", 1)),
        ("/b/sky.mp3", tag("SKY", "someone", "RED", 0)),
        ("/b/2.mp3", tag("Mill", "Someone", "Best", 1)),
        ("/f/3.mp3", tag("Sky", "Other", "Red", 1)),
        // folders are albums, and stay whole
        ("/c/Song.mp3", tag("", "", "", 0)),
        ("/d/Song.mp3", tag("", "", "", 0)),
        ("/d/01 Song.mp3", tag("Song", "", "", 0)),
        // a folder that somebody has copied, and one with a song more
        ("/old/New/1.mp3", tag("", "", "", 0)),
        ("/old/New/2.mp3", tag("", "", "", 0)),
        ("/s/New/1.mp3", tag("", "", "", 0)),
        ("/s/New/2.mp3", tag("", "", "", 0)),
        ("/t/New/1.mp3", tag("", "", "", 0)),
        ("/t/New/3.mp3", tag("", "", "", 0)),
        // a loose copy of one of them
        ("/g/x.mp3", Tag { by: "Som", ..tag("Mill", "Someone", "", 2) }),
        // silence
        ("/e/1.mp3", tag("-", "Someone", "Quiet", 1)),
        ("/e/2.mp3", tag("-", "Someone", "Quiet", 2)),
    ]);
    let lib = scan(&c, &empty());
    verify(&lib);
    assert_eq!((lib.len(), lib.songs().len()), (18, 11));
    let listed = |path: &str| lib.row(lib.by_path(path).unwrap()).is_some();
    let paths =
        ["/a/1.mp3", "/a/2.mp3", "/b/1.mp3", "/b/sky.mp3", "/b/2.mp3", "/f/3.mp3", "/c/Song.mp3", "/d/Song.mp3"];
    assert_eq!(paths.map(listed), [true, true, false, false, true, true, true, false]);
    assert_eq!(
        albums(&lib),
        [
            "Best / Someone: Mill",
            "c / : Song",
            "d / : Song Song",
            "g / Som: Mill",
            "New / : 1 3",
            "New / : 1 2",
            "Quiet / Someone: - -",
            "Red / Other: Sky",
            "Red / Someone: Sky Mill"
        ]
    );
    let album = |path: &str| lib.song(lib.by_path(path).unwrap()).album;
    assert_eq!((album("/s/New/1.mp3"), album("/s/New/2.mp3")), (album("/old/New/1.mp3"), album("/old/New/1.mp3")));
    let twin = lib.song(lib.by_path("/b/1.mp3").unwrap());
    assert_eq!((lib.album(twin.album).name, lib.folder(twin.folder).songs.len()), ("Red", 3));
    let m = Mem::new();
    store(&m, &lib).unwrap();
    assert!(same(&load(&m).unwrap(), &lib));
    // the first one goes, and the other one takes its place
    c.mem.remove("/a/1.mp3").unwrap();
    let new = scan(&c, &lib);
    verify(&new);
    assert!(new.row(new.by_path("/b/1.mp3").unwrap()).is_some());
}
#[test]
fn any_copies() {
    let mut rng = Rng::new(5);
    for _ in 0..3_000 {
        let mut one = |of: &[&'static str]| of[rng.below(of.len() as u32) as usize];
        let c = Card::default();
        for i in 0..14 {
            let path = format!("{}/{}{}.mp3", one(&["/a/New", "/b/New", "/c/New", "/d"]), one(&["", "x"]), i / 3);
            let names = (one(&["", "Sky", "Mill"]), one(&["", "하나", "Various Artists"]), one(&["", "Red", "RED"]));
            let song = Tag {
                by: one(&["", "", "두리"]),
                ..tag(names.0, names.1, names.2, one(&["", "", "1"]).len() as u16)
            };
            c.mem.put(&path, song.file());
        }
        let lib = scan(&c, &empty());
        verify(&lib);
        assert!(same(&scan(&c, &lib), &lib));
        let m = Mem::new();
        store(&m, &lib).unwrap();
        assert!(same(&load(&m).unwrap(), &lib));
    }
}
/// What games bring lies in its folder and in no list. A short piece among songs, or one with a name, is a song.
#[test]
fn sounds_are_no_songs() {
    let mut c = Card::default();
    let wav = |ms: u32| {
        let n = 8 * ms;
        let mut b = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data".to_vec();
        b.extend(n.to_le_bytes());
        b.resize(b.len() + n as usize, 128);
        b
    };
    for (path, ms) in [
        ("/game/step/1.wav", 300),
        ("/game/step/2.wav", 3_900),
        ("/game/music/calm.wav", 60_000),
        // sounds beside music of one's own
        ("/music/x/a.wav", 300),
        ("/music/x/b.wav", 300),
        ("/music/x/c.wav", 300),
        ("/music/Someone - Tune.wav", 70_000),
        ("/music/y/One.wav", 80_000),
        ("/m/01 Song.wav", 40_000),
        ("/m/02 Between.wav", 4_000),
        ("/m/03 Song.wav", 50_000),
    ] {
        c.mem.put(path, wav(ms));
    }
    let look = |c: &Card, old| finish(Scan::new(old), c).unwrap();
    let lib = look(&c, empty());
    verify(&lib);
    let songs: Vec<_> = lib.songs().iter().map(|&i| lib.song(i).title).collect();
    assert_eq!((songs, lib.len()), (vec!["Between", "One", "Song", "Song", "Tune"], 11));
    assert_eq!(albums(&lib), ["m / : Song Between Song", "music / Someone: Tune", "y / : One"]);
    let step = lib.folder(lib.by_path("/game/step/1.wav").map(|i| lib.song(i).folder).unwrap());
    assert_eq!(step.songs.len(), 2);
    let sound = lib.song(step.songs[0]);
    assert_eq!((lib.album(sound.album).name, sound.ms, lib.row(sound.id)), ("", 300, None));
    let m = Mem::new();
    store(&m, &lib).unwrap();
    let back = load(&m).unwrap();
    assert!(same(&back, &lib));
    verify(&back);
    // nothing but sounds on the card
    c.mem = Mem::new();
    c.mem.put("/x.wav", wav(300));
    let lib = look(&c, empty());
    verify(&lib);
    assert_eq!((lib.len(), lib.songs().len(), lib.albums(), lib.artists()), (1, 0, 0, 0));
    store(&m, &lib).unwrap();
    assert!(same(&load(&m).unwrap(), &lib));
}
/// They hold a record together, and nobody is called that.
#[test]
fn various_artists() {
    let by = |title, artist, album, by| Tag { by, ..tag(title, artist, album, 0) };
    let c = Card::new(&[
        ("/a/1.mp3", by("a", "하나", "Hits", "Various Artists")),
        ("/b/2.mp3", by("b", "두리", "Hits", "various artists")),
        ("/a/3.mp3", by("c", "하나", "Hits 2", "V.A.")),
        ("/a/4.mp3", by("d", "", "Hits 3", "Various Artists")),
        ("/a/5.mp3", by("e", "Various Artists", "Hits 4", "")),
        ("/a/6.mp3", by("f", "Vanessa", "Hits 5", "")),
    ]);
    let lib = scan(&c, &empty());
    verify(&lib);
    assert_eq!(
        albums(&lib),
        ["Hits / : a b", "Hits 2 / 하나: c", "Hits 3 / : d", "Hits 4 / : e", "Hits 5 / Vanessa: f"]
    );
    assert_eq!(
        artists(&lib),
        ["두리: b (Hits)", "하나: a c (Hits, Hits 2)", "Vanessa: f (Hits 5)", ": d e (Hits 3, Hits 4)"]
    );
}
#[test]
fn a_file_with_a_new_name_and_one_that_is_gone() {
    let c = card(300, 5);
    for p in ["/Music/a.m3u8", "/lists/deep/b.M3U", "/far/away/c.mp4"] {
        c.mem.put(p, [0]);
    }
    let first = scan(&c, &empty());
    c.opened();
    let mut lib = first.clone();
    let mut r = Rng::new(7);
    for i in 0..60 {
        let id = r.below(lib.len() as u32);
        let path = lib.song(id).path();
        let name = format!("{} {i}.mp3", ["새 이름", "aé", "0"][r.below(3) as usize]);
        let new = (r.below(3) > 0).then_some(&name[..]);
        match new {
            Some(name) => c.mem.rename(&path, &ft_base::files::join(ft_base::files::folder(&path), name)).unwrap(),
            None => c.mem.remove(&path).unwrap(),
        }
        let s = Scan::with(lib.clone(), reader()).of_change(id, new).unwrap();
        lib = finish(s, &c).unwrap();
        assert_eq!(c.opened(), new.is_some() as u32);
        verify(&lib);
        if i % 12 == 0 {
            // the same as if everything had been read anew, and the next look finds nothing to do
            let new = scan(&c, &empty());
            let sides = |l: &Library| {
                let all = (0..l.folders() as u32).chain([NONE as u32]).flat_map(|d| l.beside(d as u16));
                let mut all: Vec<String> = all.map(String::from).collect();
                all.sort();
                all
            };
            let all = |l: &Library| (l.songs.clone(), l.dirs.clone(), l.albums.clone(), l.genres.clone(), l.beside);
            assert!(all(&lib) == all(&new) && sides(&lib) == sides(&new), "{i}");
            assert!(Arc::ptr_eq(&scan(&c, &lib), &lib));
            c.opened();
        }
    }
    // the last song of a card
    let c = Card::new(&[("/x/y.mp3", tag("y", "", "", 0))]);
    let lib = scan(&c, &empty());
    let s = Scan::with(lib.clone(), reader()).of_change(0, None).unwrap();
    assert_eq!(finish(s, &c).unwrap().len(), 0);
}
#[test]
fn another_order_without_the_card() {
    let c = card(400, 6);
    for p in ["/Music/a.m3u8", "/lists/b.M3U", "/far/away/c.mp4"] {
        c.mem.put(p, [0]);
    }
    let first = scan(&c, &empty());
    c.opened();
    for code in ["en", "ja", "sv", "ru", "ko"] {
        let order = Arc::new(Order::new(Order::of(ft_text::tongue::by_code(code).unwrap()), Readings::None));
        let new = finish(Scan::anew(first.clone(), order.clone()).unwrap(), &Card::default()).unwrap();
        assert_eq!((new.order(), new.len()), (Some(order.number()), first.len()));
        verify(&new);
        // the same as if the card had been read in this order, and there is nothing more to do
        let mut s = Scan::with(empty(), reader());
        s.sort_by(order);
        let read = finish(s, &c).unwrap();
        assert!(new.songs == read.songs, "{code} songs");
        assert!(new.albums == read.albums, "{code} albums");
        assert!(new.dirs == read.dirs, "{code} folders");
        c.opened();
        assert!(Arc::ptr_eq(&scan(&c, &new), &new) && c.opened() == 0);
        let m = Mem::new();
        store(&m, &new).unwrap();
        let back = load(&m).unwrap();
        assert!(same(&back, &new) && back.order() == new.order());
        verify(&back);
    }
}
/// What a file says about how its names are read is there for finding and sorting, and nowhere else.
#[test]
fn how_names_are_read() {
    let c = Card::new(&[
        ("/a/01 夏.mp3", tag("夏^なつ", "宇多田ヒカル^Utada, Hikaru", "四季^しき", 1)),
        ("/a/02 いぬ.mp3", tag("いぬ", "宇多田ヒカル", "四季", 2)),
        ("/a/03 はる.mp3", tag("はる^はる", "宇多田ヒカル", "四季", 3)),
        ("/b/x.mp3", tag("Zebra^A Zebra", "방탄소년단^BTS", "Best^ベスト", 1)),
        ("/b/y.mp3", tag("Yes", "Abba", "Best", 2)),
        ("/b/z.mp3", tag("Yes 2", "Cat", "Best", 3)),
        ("/c/鳥.mp3", tag("^とり", "", "", 0)),
    ]);
    let in_order = |code| {
        let mut s = Scan::with(empty(), reader());
        s.sort_by(Arc::new(Order::new(Order::of(ft_text::tongue::by_code(code).unwrap()), Readings::None)));
        finish(s, &c).unwrap()
    };
    let who = |l: &Library| artists(l).iter().map(|a| a.split(':').next().unwrap().to_string()).collect::<Vec<_>>();
    let ja = in_order("ja");
    assert_eq!(titles(&ja, ja.songs()), ["いぬ", "夏", "はる", "鳥", "Yes", "Yes 2", "Zebra"]);
    let en = in_order("en");
    assert_eq!(who(&en)[..4], ["Abba", "방탄소년단", "Cat", "宇多田ヒカル"]);
    // the shelves know it too
    let shelves: Vec<_> = en.heads(Sorted::Artists).iter().map(|h| h.row).collect();
    assert_eq!(shelves[..4], [0, 1, 2, 3]);
    let find = |l: &Library, typed: &str| {
        let mut f = Finder::default();
        f.ask(typed, l);
        while !f.step(l, 3) {}
        let name = |h: &Hit| match *h {
            Hit::Song(i) => l.song(i).title.to_string(),
            Hit::Album(i) => l.album(i).name.to_string(),
            Hit::Artist(i) => l.artist(i).name.to_string(),
        };
        f.hits().iter().take(1).map(name).collect::<String>()
    };
    let m = Mem::new();
    store(&m, &ja).unwrap();
    let back = load(&m).unwrap();
    assert!(same(&back, &ja));
    // another order without the card keeps the readings
    let ko = Arc::new(Order::new(1, Readings::None));
    let ko = finish(Scan::anew(Arc::new(back), ko).unwrap(), &Card::default()).unwrap();
    for l in [&ja, &en, &ko] {
        for (typed, name) in [
            ("なつ", "夏"),
            ("utada h", "宇多田ヒカル"),
            ("hikaru utada", "宇多田ヒカル"),
            ("bts", "방탄소년단"),
            ("しき", "四季"),
            ("べすと", "Best"),
            ("四季", "四季"),
        ] {
            assert_eq!(find(l, typed), name, "{typed}");
        }
    }
    // a song that changes brings the reading along, also for a name that is known already
    c.mem.put("/b/y.mp3", tag("Yes", "宇多田ヒカル^うただ ひかる", "", 2).file());
    let new = scan(&c, &ko);
    verify(&new);
    assert_eq!(find(&new, "bts"), "방탄소년단");
}
#[test]
fn folders_and_what_lies_beside() {
    let mut c = Card::new(&[
        ("/Music/b/2집/x.mp3", tag("x", "", "", 0)),
        ("/Music/b/10집/y.mp3", tag("y", "", "", 0)),
        ("/Music/b/1.mp3", tag("1", "", "", 0)),
        ("/Music/a/z.mp3", tag("z", "", "", 0)),
        ("/Music/3ds/ok.mp3", tag("ok", "", "", 0)),
        ("/3DS/app/no.mp3", tag("no", "", "", 0)),
        ("/Music/.hidden/no.mp3", tag("no", "", "", 0)),
        ("/Music/._1.mp3", tag("no", "", "", 0)),
    ]);
    for p in
        ["/Music/b/Cover.JPG", "/Music/b/p1.png", "/Music/b/p2.png", "/Music/b/p3.png", "/photos/x.jpg", "/lists/a.M3U"]
    {
        c.mem.put(p, [0]);
    }
    let lib = scan(&c, &empty());
    verify(&lib);
    let paths: Vec<_> = (0..lib.folders() as u32).map(|i| lib.folder(i).path).collect();
    assert_eq!(paths, ["/Music", "/Music/a", "/Music/b", "/Music/b/2집", "/Music/b/10집", "/Music/3ds"]);
    let mut pictures: Vec<_> = lib.pictures(2).collect();
    pictures.sort();
    assert_eq!(pictures, ["Cover.JPG", "p1.png", "p2.png"]);
    assert_eq!((lib.pictures(5).count(), lib.pictures(u32::MAX).count()), (0, 0));
    assert_eq!(lib.lists().collect::<Vec<_>>(), ["/lists/a.M3U"]);
    // a picture among the photos is nothing new, a cover is
    c.opened();
    c.mem.put("/photos/y.jpg", [0]);
    assert!(Arc::ptr_eq(&scan(&c, &lib), &lib));
    c.mem.put("/Music/a/cover.jpg", [0]);
    let new = scan(&c, &lib);
    assert_eq!((new.pictures(1).collect::<Vec<_>>(), c.opened()), (vec!["cover.jpg"], 0));
    // a folder that cannot be read keeps what was known, also further down
    c.bad_folders.push("/Music/b".into());
    c.mem.put("/Music/new.mp3", tag("new", "", "", 0).file());
    let mut s = Scan::with(new.clone(), reader());
    while s.step(&c).unwrap().is_none() {}
    assert_eq!((s.progress().skipped, s.progress().full), (1, false));
    let lib = finish(s, &c).unwrap();
    assert_eq!(lib.len(), new.len());
}
#[test]
fn nothing_to_look_at() {
    let lib = scan(&Card::default(), &empty());
    verify(&lib);
    assert_eq!((lib.len(), lib.albums(), lib.artists()), (0, 0, 0));
    let c = Card::new(&[("/a.mp3", tag("a", "", "", 0))]);
    let lib = scan(&c, &lib);
    assert_eq!(lib.len(), 1);
    c.mem.remove("/a.mp3").unwrap();
    assert_eq!(scan(&c, &lib).len(), 0);
    // numbers of things that are not there
    let s = lib.song(77);
    assert_eq!((s.title, s.broken, s.album, lib.album(s.album).name), ("", true, NONE as u32, ""));
    assert_eq!((lib.artist(9).songs.len(), lib.folder(9).parent, lib.folded(9)), (0, None, [""; 3]));
}
#[test]
fn only_new_songs_are_opened() {
    let c = card(3000, 1);
    let first = scan(&c, &empty());
    verify(&first);
    assert_eq!((first.len(), c.opened()), (3000, 3000));
    assert!(Arc::ptr_eq(&scan(&c, &first), &first));
    assert_eq!(c.opened(), 0);

    c.mem.put("/Music/new/song.mp3", tag("New", "Somebody", "Songs", 1).file());
    let second = scan(&c, &first);
    verify(&second);
    assert_eq!((second.len(), c.opened()), (3001, 1));
    // the same as if everything had been read anew
    assert!(same(&second, &scan(&c, &empty())));
    c.opened();

    // one song grows, one goes
    let (a, b) = (first.song(7).path(), first.song(1500).path());
    c.mem.put(&a, tag("Another", "Somebody", "Songs", 2).file());
    c.mem.remove(&b).unwrap();
    let third = scan(&c, &second);
    verify(&third);
    assert_eq!((third.len(), c.opened(), third.by_path(&b)), (3000, 1, None));
    assert_eq!(third.song(third.by_path(&a).unwrap()).title, "Another");
    for (old, new) in renumber(&first, &third).unwrap().iter().enumerate() {
        let path = first.song(old as u32).path();
        assert_eq!(new.map(|i| third.song(i).path()), (path != b).then_some(path));
    }
}
#[test]
fn stored_and_loaded() {
    for n in [0, 1, 10, 3000] {
        let c = card(n, 2);
        let lib = scan(&c, &empty());
        let m = Mem::new();
        store(&m, &lib).unwrap();
        let back = load(&m).unwrap();
        assert!(same(&back, &lib), "{n}");
        verify(&back);
        assert!(Arc::ptr_eq(&scan(&c, &lib), &lib));
        assert_eq!(m.paths(), ["/3ds/Fliptune/library.ftl"]);
    }
}
/// Indexes written by the programs of the hub at 0cd8265 (version 3, no films yet) and 9b2fd0c (4, no genres) for this card
fn older() -> Card {
    let c = card(150, 21);
    c.mem.put("/m/sound.mp4", tag("Only sound", "Someone", "", 0).file());
    c.mem.put("/m/trip.mp4", b"Trip||||0|0|0|4|Holiday".to_vec());
    c.mem.put("/m/hurt.mp3", b"?".to_vec());
    c
}
#[test]
fn an_index_of_an_older_version() {
    for (version, index) in [(3, &include_bytes!("old/3.ftl")[..]), (4, include_bytes!("old/4.ftl"))] {
        let (c, m) = (older(), Mem::new());
        let fresh = scan(&c, &empty());
        c.opened();
        m.put("/3ds/Fliptune/library.ftl", index.to_vec());
        if !ft_media::ALL_CODECS {
            assert!(load(&m).is_err(), "an index from the full build must be rescanned");
            continue;
        }
        let old = Arc::new(load(&m).unwrap());
        verify(&old);
        // a file that nothing can play has nothing to say
        assert_eq!((old.len() - old.unasked(), old.genres()), (1, 0));
        // it is stored as it is; the songs that wait are still known as such
        store(&m, &old).unwrap();
        assert!(same(&load(&m).unwrap(), &old));

        // Version 12 also invalidated the offsets of covers in FLAC and Ogg.
        // A song with both a reading and a picture should be visited only once.
        let changed = |i: &u32| {
            old.song(*i).title.contains(|c| matches!(c, 'ぁ'..='\u{9fff}'))
                || matches!(ft_base::files::ext(old.file(*i)).as_str(), "flac" | "ogg" | "oga" | "opus")
        };
        let expected = (0..old.len() as u32).filter(changed).count() as u32;
        let mut s = Scan::with(old.clone(), reader());
        while !s.finished() {
            _ = s.step(&c).unwrap();
        }
        assert_eq!((s.progress().songs, s.progress().read), (152, expected + (version == 3) as u32));
        let new = scan(&c, &old);
        verify(&new);
        assert!(same(&new, &fresh), "{version}");
        assert_eq!(new.unasked(), 0);
        c.opened();
        assert!(Arc::ptr_eq(&scan(&c, &new), &new) && c.opened() == 0);
    }
}
/// Writes them. `old/README.md` says how.
#[test]
#[ignore]
fn write_an_index() {
    let m = Mem::new();
    store(&m, &scan(&older(), &empty())).unwrap();
    std::fs::write("index.ftl", m.read("/3ds/Fliptune/library.ftl", usize::MAX).unwrap()).unwrap();
}
/// Many songs are asked: what was learned is kept when the player is closed in the middle.
#[test]
fn genres_a_piece_at_a_time() {
    let c = card(3000, 2);
    let fresh = scan(&c, &empty());
    let m = Mem::new();
    store(&m, &fresh).unwrap();
    let mut old = load(&m).unwrap();
    old.songs.iter_mut().for_each(|r| r.genre = [ASK, NONE]);
    let (mut lib, mut opened) = (Arc::new(old), 0);
    let mut parts = 0;
    c.opened();
    while lib.unasked() > 0 {
        let left = lib.unasked();
        let mut s = Scan::with(lib.clone(), reader());
        lib = loop {
            if let Some(new) = s.step(&c).unwrap() {
                break new;
            }
        };
        verify(&lib);
        assert_eq!(s.progress().read, 0);
        assert!(lib.unasked() < left);
        opened += c.opened();
        parts += 1;
    }
    // songs asked while the library was being made are asked again, for here it is closed at once after each part
    assert!((4..=9).contains(&parts) && opened < 3_600, "{parts} {opened}");
    assert!(same(&lib, &fresh));
}
#[test]
fn genres_by_their_name() {
    let song = |genre: &'static str, album: &'static str, track| Tag { genre, ..tag("S", "A", album, track) };
    let lib = scan(
        &Card::new(&[
            ("/1.mp3", song("Hip-Hop; Rap; Third", "Z", 1)),
            ("/2.mp3", song("hip hop", "B", 1)),
            ("/3.mp3", song("Hip Hop", "C", 1)),
            ("/4.mp3", song("Hip Hop", "C", 2)),
            ("/5.mp3", song("R&B/Soul", "C", 3)),
            ("/6.mp3", song(" ; ", "C", 4)),
            ("/7.mp3", song("Rap; rap", "Z", 2)),
            ("/8.mp3", song("", "Z", 3)),
        ]),
        &empty(),
    );
    verify(&lib);
    let line = |i| {
        let g = lib.genre(i);
        let of = |v: &[u32], f: &dyn Fn(u32) -> String| v.iter().map(|&i| f(i)).collect::<Vec<_>>().join(" ");
        let songs = of(g.songs, &|i| lib.song(i).file[..1].into());
        format!("{}: {songs} ({})", g.name, of(g.albums, &|i| lib.album(i).name.into()))
    };
    let all: Vec<_> = (0..lib.genres() as u32).map(line).collect();
    assert_eq!(all, ["Hip Hop: 2 3 4 1 (B C Z)", "R&B/Soul: 5 (C)", "Rap: 1 7 (Z)", ": 6 8 (C Z)"]);
}
#[test]
fn a_power_cut_while_storing() {
    let (old, new) = (scan(&card(200, 3), &empty()), scan(&card(300, 4), &empty()));
    let whole = {
        let m = Mem::new();
        store(&m, &new).unwrap();
        m.size("/3ds/Fliptune/library.ftl").unwrap() as usize
    };
    let mut r = Rng::new(5);
    let mut cuts: Vec<usize> = (0..300).map(|_| r.below(whole as u32) as usize).collect();
    cuts.extend(0..40);
    cuts.extend(whole - 100..whole + 20);
    let (mut olds, mut news) = (0, 0);
    for cut in cuts {
        let m = Mem::new();
        store(&m, &old).unwrap();
        let dying = Mortal::new(m, cut);
        let done = store(&dying, &new).is_ok();
        let back = load(&dying.card).unwrap();
        assert!(if same(&back, &new) { true } else { !done && same(&back, &old) }, "{cut}");
        *if back.len() == new.len() { &mut news } else { &mut olds } += 1;
        // and the next time it works
        store(&dying.card, &new).unwrap();
        assert!(same(&load(&dying.card).unwrap(), &new));
    }
    assert!(olds > 100 && news > 10);
}
#[test]
fn damage_is_noticed() {
    let lib = scan(&card(400, 6), &empty());
    let m = Mem::new();
    store(&m, &lib).unwrap();
    let path = "/3ds/Fliptune/library.ftl";
    let good = m.read(path, usize::MAX).unwrap();
    let mut r = Rng::new(7);
    for i in 0..2000 {
        let mut bad = good.clone();
        match i % 4 {
            0 => bad.truncate(r.below(good.len() as u32) as usize),
            1 => bad.push(0),
            _ => {
                for _ in 0..1 + r.below(3) {
                    let at = r.below(good.len() as u32) as usize;
                    bad[at] ^= 1 << r.below(8);
                }
            }
        }
        if bad != good {
            m.write(path, &bad).unwrap();
            assert!(load(&m).is_err());
        }
    }
    assert_eq!(load(&Mem::new()).err(), Some(Error::Missing));
}
/// The checksums are right but the contents are not: nothing may lead out of the lists.
#[test]
fn a_false_index_is_harmless() {
    let lib = scan(&card(120, 8), &empty());
    let m = Mem::new();
    store(&m, &lib).unwrap();
    let path = "/3ds/Fliptune/library.ftl";
    let good = m.read(path, usize::MAX).unwrap();
    let (mut r, mut passed) = (Rng::new(9), 0);
    for _ in 0..20_000 {
        let mut bad = good.clone();
        let at = r.below((good.len() - crate::index::END) as u32) as usize;
        bad[at] = r.next() as u8;
        crate::index::seal(&mut bad);
        m.write(path, &bad).unwrap();
        let Ok(lib) = load(&m) else { continue };
        passed += 1;
        for i in 0..lib.len() as u32 {
            let s = lib.song(i);
            _ = (s.path(), lib.folded(i), lib.album(s.album).songs.len(), lib.artist(s.performer).songs.len());
            _ = (lib.by_mark(lib.mark(i)), lib.genre(s.genres[0]).songs.len());
        }
    }
    assert!(passed > 1000);
}
#[test]
fn a_new_card_in_parts() {
    let c = card(2100, 10);
    let mut s = Scan::with(empty(), reader()).in_parts();
    let mut parts = vec![];
    loop {
        if let Some(lib) = s.step(&c).unwrap() {
            verify(&lib);
            // what is read while one is being made is partly in it
            parts.push((lib.len(), lib.unread(), s.finished()));
            if s.finished() {
                assert!(same(&lib, &scan(&c, &empty())));
                break;
            }
            if parts.len() == 5 {
                // switched off and on again: the rest is read, no more
                c.opened();
                let rest = scan(&c, &lib);
                assert_eq!((rest.unread(), c.opened()), (0, lib.unread() as u32));
                assert!(same(&rest, &scan(&c, &empty())));
            }
        }
        let p = s.progress();
        assert!(p.done <= p.songs && p.read <= p.songs);
    }
    assert_eq!(
        parts,
        [
            (292, 292, false),
            (403, 403, false),
            (2100, 2097, false),
            (2100, 1572, false),
            (2100, 1047, false),
            (2100, 522, false),
            (2100, 0, true)
        ]
    );
}
/// Songs are read while a library is put together. Of a file with several songs it has all or the file as one.
#[test]
fn numbers_go_on_while_a_library_is_made() {
    let c = card(1500, 11);
    for i in 0..60 {
        c.mem.put(&format!("/chips/{i}.ogg"), tag("One+Two+", "Chip", "", 0).file());
    }
    let mut s = Scan::with(empty(), reader()).in_parts();
    let (mut most, mut still, mut done, mut parts) = (0, 0, 0, 0);
    while !s.finished() {
        if let Some(lib) = s.step(&c).unwrap() {
            verify(&lib);
            parts += 1;
            for i in 0..60 {
                let path = format!("/chips/{i}.ogg");
                assert!(lib.songs_of(&path).is_empty() || [1, 3].contains(&lib.songs_of(&path).len()));
                assert!(lib
                    .songs_of(&path)
                    .iter()
                    .all(|&s| (lib.song(s).piece > 0) == (lib.songs_of(&path).len() == 3)));
            }
            assert!(!s.finished() || same(&lib, &scan(&c, &empty())));
        }
        let p = s.progress();
        still = if p.known && p.done > 0 && p.done < p.songs && p.done == done { still + 1 } else { 0 };
        (most, done) = (most.max(still), p.done);
    }
    assert!(parts > 5);
    // but for the end of the building that such a file has to wait for
    assert!(most < 60, "{most}");
}
/// The last library must find its place beside the one that is shown, so a large one on the way is left out.
#[test]
fn a_new_card_and_little_memory() {
    let c = card(2100, 10);
    let mut s = Scan::with(empty(), reader()).in_parts();
    let mut parts = vec![];
    while !s.finished() {
        s.room = 100_000;
        parts.extend(s.step(&c).unwrap());
    }
    assert_eq!(parts.iter().map(|l| (l.len(), l.unread())).collect::<Vec<_>>(), [(292, 292), (2100, 0)]);
    assert!(same(&parts[1], &scan(&c, &empty())));
}
#[test]
fn a_large_folder_yields_between_pages() {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    let mut c = Card::default();
    for n in 0..2048 {
        c.mem.put(&format!("/m/{n:04} Song {n}_extra.mp3"), Tag::default().file());
    }
    c.mem.put(
        "/m/00.cue",
        b"FILE \"z.flac\" WAVE\n TRACK 01 AUDIO\n INDEX 01 00:00:00\n TRACK 02 AUDIO\n INDEX 01 00:05:00\n".to_vec(),
    );
    c.mem.put("/m/z.flac", tag("Record", "Artist", "", 0).file());
    for n in 0..12 {
        c.mem.put(&format!("/m/{:04}.jpg", n * 100), vec![]);
    }
    let want = scan(&c, &empty());
    assert_eq!(want.songs_of("/m/z.flac").len(), 2);
    let pages = Arc::new(AtomicU32::new(0));
    c.pages = Some(pages.clone());
    let mut s = Scan::with(empty(), reader()).in_parts();
    let mut most = 0;
    while !s.finished() {
        let (read, songs) = (pages.load(Relaxed), s.progress().songs);
        if let Some(lib) = s.step(&c).unwrap() {
            assert_eq!(lib.songs_of("/m/z.flac").len(), 2);
            if s.finished() {
                assert!(same(&lib, &want));
            }
        }
        assert!(pages.load(Relaxed) - read <= 1);
        most = most.max(s.progress().songs.saturating_sub(songs));
    }
    assert!(most <= 32, "{most} songs in one step");
    assert_eq!(pages.load(Relaxed), 2 + 65 + 1, "no repeated reads");
    assert!(Arc::ptr_eq(&scan(&c, &want), &want));
    c.bad_folders.push("/m".into());
    let kept = scan(&c, &want);
    assert_eq!(kept.len(), want.len());
    assert_eq!(kept.songs_of("/m/z.flac").len(), 2);
}
#[test]
fn the_card_is_pulled_out() {
    struct Pulled<'a>(&'a Card, std::sync::atomic::AtomicI32);
    impl Pulled<'_> {
        fn left(&self) -> Res<()> {
            let n = self.1.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
            if n > 0 {
                Ok(())
            } else {
                Err(Error::Io(-1))
            }
        }
    }
    impl Files for Pulled<'_> {
        fn open(&self, p: &str) -> Res<Box<dyn ft_base::Source>> {
            self.left()?;
            self.0.open(p)
        }
        fn list(&self, d: &str, each: &mut dyn FnMut(ft_base::Entry) -> bool) -> Res<()> {
            self.left()?;
            self.0.list(d, each)
        }
        fn size(&self, _: &str) -> Res<u64> {
            unreachable!()
        }
        fn write(&self, _: &str, _: &[u8]) -> Res<()> {
            unreachable!("a scan never writes")
        }
        fn write_at(&self, _: &str, _: u64, _: &[u8]) -> Res<()> {
            unreachable!()
        }
        fn remove(&self, _: &str) -> Res<()> {
            unreachable!()
        }
        fn rename(&self, _: &str, _: &str) -> Res<()> {
            unreachable!()
        }
        fn make_dir(&self, _: &str) -> Res<()> {
            unreachable!()
        }
    }
    let c = card(60, 11);
    let calls = 60 + scan(&c, &empty()).folders() as i32;
    let mut whole = 0;
    for n in 0..calls + 20 {
        let got = finish(Scan::with(empty(), reader()), &Pulled(&c, n.into()));
        whole += got.is_ok() as i32;
        assert!(got.is_err() || got.unwrap().unread() == 0);
    }
    assert!(whole > 0 && whole < 25, "{whole}");
}
#[test]
fn more_than_there_is_room_for() {
    let c = Card::default();
    let file = tag("", "", "", 0).file();
    for i in 0..20_300 {
        c.mem.put(&format!("/m/{}/{i}.mp3", i / 100), file.clone());
    }
    let mut deep = String::from("/deep");
    for _ in 0..14 {
        c.mem.put(&format!("{deep}/x.mp3"), file.clone());
        deep.push_str("/in");
    }
    let mut s = Scan::with(empty(), reader());
    let lib = loop {
        if let Some(lib) = s.step(&c).unwrap() {
            break lib;
        }
    };
    let p = s.progress();
    assert_eq!((lib.len(), p.over, p.skipped, p.full), (20_000, 312, 1, true));
    verify(&lib);
    assert!(Arc::ptr_eq(&scan(&c, &lib), &lib));
    let m = Mem::new();
    store(&m, &lib).unwrap();
    assert!(same(&load(&m).unwrap(), &lib));
}
/// A codec that is missing in `Codec::ALL` would make its songs unplayable after the first restart. When this does not
/// compile, there is a new one: write it down here and there.
#[test]
fn every_codec_has_a_number() {
    use ft_media::Codec::*;
    for c in ft_media::Codec::ALL {
        match c {
            Mp3 | Aac | Flac | Opus | Vorbis | Alac | Pcm | Tta | WavPack | Ape | Mpc7 | Mpc8 | Tak | Ac3 | Eac3 => {}
            Dts | AmrNb | AmrWb | Speex | DsdLsbfPlanar | DsdMsbfPlanar | DsdMsbf | Wma1 | Wma2 | WmaPro => {}
            WmaLossless | WmaVoice | Disc | Render | TrueHd | Mlp | Atrac1 | Atrac3 | Atrac3p | Atrac9 | Hca | Xma1
            | Xma2 => {}
            Als | Shorten | Ra144 | Ra288 | Cook | Sipr | Ralf | Qdm2 | Qdmc | Mace3 | Mace6 | Qcelp | TwinVq | Gsm => {
            }
            GsmMs | G722 | G7231 | G726 | G726Le | G728 | G729 | Ilbc | Evrc | TrueSpeech | Dss | Nellymoser | Sbc => {}
            AptX | AptXHd | Qoa | Osq | Rka | WavArc | Bonk | Dfpwm | MsnSiren | Acm | Adpcm | Sdx2 | Cbd2 | Snd1
            | Imc | Iac | Lc3 | Usac | Xll | Mpegh => {}
        }
        assert_eq!(crate::codec(c as u8), Some(c));
    }
    assert_eq!(crate::codec(0), None);
}
#[test]
fn a_place_keeps_its_wrapping() {
    use ft_media::Wrapping::*;
    for kind in [Plain, Unsync, OggBase64, Id3Text, Ogg, Deflate] {
        assert_eq!(crate::place([1, 2], kind as u8 | 0xF0).kind, kind);
    }
}
#[test]
fn a_handmade_one() {
    let lib = library(&[("/a/1.mp3", "One", "A", "X"), ("/a/2.mp3", "Two", "A", "X")]);
    assert_eq!(albums(&lib), ["X / A: One Two"]);
    assert_eq!(lib.songs.iter().filter(|s| s.flags & UNREAD != 0).count(), 0);
}

#[test]
fn what_it_costs() {
    for (n, memory, on_card) in [(3_000, 700_000, 430_000), (20_000, 4_600_000, 2_900_000)] {
        let c = card(n, 12);
        steps();
        let lib = scan(&c, &empty());
        let build = steps();
        let m = Mem::new();
        let writes = store(&m, &lib).unwrap();
        let size = m.size("/3ds/Fliptune/library.ftl").unwrap() as usize;
        load(&m).unwrap();
        let load = steps();
        let ms = |v: &[i32]| (v.iter().sum::<i32>() / 268_000, *v.iter().max().unwrap() as f32 / 268_000.0);
        println!(
            "{n} songs, {} albums, {} artists, {} folders: {} bytes in memory, {size} on the card in {writes} writes\n\
             estimated for an old 3DS: made in {:?} ms (all, longest step), loaded in {:?} ms and {} ms of reading",
            lib.albums(),
            lib.artists(),
            lib.folders(),
            lib.bytes(),
            ms(&build),
            ms(&load),
            size / 5_000,
        );
        assert!(lib.bytes() < memory && size < on_card);
        assert!(build.iter().chain(&load).all(|&c| c < 8 * 268_000));
    }
}

#[test]
fn a_card_that_stumbles_over_a_song() {
    let tag = |title| Tag { title, artist: "Someone", ..Tag::default() };
    let card = Card::new(&[("/m/a.mp3", tag("One")), ("/m/b.mp3", tag("Two"))]);
    let bad = ft_base::Moody { card: &card, fails: |call: &str, path: &str| call == "open" && path == "/m/b.mp3" };
    let song = |lib: &Library| {
        let s = lib.song(lib.by_path("/m/b.mp3").unwrap());
        (String::from(s.title), s.broken)
    };
    let first = scan(&bad, &Arc::new(Library::empty()));
    assert_eq!(song(&first), ("b".into(), false));
    assert_eq!(song(&scan(&card, &first)), ("Two".into(), false), "only a moment");
    let second = scan(&bad, &first);
    assert!(song(&second).1, "it never answers");
    assert!(Arc::ptr_eq(&scan(&bad, &second), &second), "and is left alone from now on");
}

#[test]
fn a_song_identified_while_looking_for_films_is_read_only_once() {
    let c = Card::new(&[
        ("/m/a.mp4", tag("Song", "Artist", "Album", 1)),
        ("/m/b.webm", tag("A+B", "Artist", "Album", 2)),
        ("/m/c.mkv", Tag { genre: "Rock", ..Tag::default() }),
    ]);
    c.mem.put("/m/d.mov", b"Film||||0|0|0|4".to_vec());
    let first = scan(&c, &empty());
    verify(&first);
    assert_eq!((first.len(), first.films().len(), first.unread()), (4, 1, 0));
    assert_eq!(first.song(first.by_path("/m/a.mp4").unwrap()).title, "Song");
    assert_eq!(first.songs_of("/m/b.webm").len(), 2);
    assert_eq!(c.opened(), 4);
    assert!(Arc::ptr_eq(&scan(&c, &first), &first));
    assert_eq!(c.opened(), 0);
}
#[test]
fn films_are_no_songs() {
    let tag = |title| Tag { title, artist: "Someone", ..Tag::default() };
    let card = Card::new(&[("/m/a.mp3", tag("One")), ("/m/sound.mp4", tag("Two")), ("/m/book.m4a", tag("Three"))]);
    let film = |path: &str, title: &str| card.mem.put(path, format!("{title}||||0|0|0|4").into_bytes());
    film("/Video/trip.mp4", "Trip");
    film("/m/cover.m4a", "A song with a moving cover");
    card.mem.put("/Video/old.avi", vec![0; 70]);
    let first = scan(&card, &Arc::new(Library::empty()));
    let films = |l: &Library| l.films().map(|f| String::from(f.0)).collect::<Vec<_>>();
    assert_eq!(films(&first), ["/Video/old.avi", "/Video/trip.mp4"]);
    assert_eq!((first.len(), first.by_path("/Video/trip.mp4")), (4, None));
    assert!(first.by_path("/m/sound.mp4").is_some(), "only sound in it");
    let opened = || card.opened.load(std::sync::atomic::Ordering::Relaxed);
    let n = opened();
    assert!(Arc::ptr_eq(&scan(&card, &first), &first) && opened() == n, "nothing is opened again");
    let m = Mem::new();
    store(&m, &first).unwrap();
    assert_eq!(films(&load(&m).unwrap()), films(&first));
    card.mem.remove("/Video/old.avi").unwrap();
    let second = scan(&card, &first);
    assert_eq!((films(&second), second.len()), (vec![String::from("/Video/trip.mp4")], 4));
    assert_eq!(films(&finish(Scan::with(second, reader()).retry(), &card).unwrap()), ["/Video/trip.mp4"]);
}
/// The folders of a full card take minutes. A film whose ending alone does not tell stood nowhere until all of them were known,
/// while those beside it were on the shelf.
#[test]
fn films_come_with_the_first_songs() {
    let c = card(2100, 10);
    c.mem.put("/!Movies/trip.mp4", b"Trip||||0|0|0|4".to_vec());
    c.mem.put("/!Movies/old.avi", vec![0; 70]);
    let mut s = Scan::with(empty(), reader()).in_parts();
    let mut parts = vec![];
    while !s.finished() {
        let known = s.progress().known;
        parts.extend(s.step(&c).unwrap().map(|l| (l.films().len(), known)));
    }
    assert_eq!(parts[..3], [(1, false), (2, false), (2, true)]);
    assert!(parts[3..].iter().all(|p| p.0 == 2));
}
#[test]
fn films_lie_by_their_names() {
    let mut v = ["/a/Part 10.avi", "/z/part 2.avi", "/b/Part 2.avi", "/Part.avi", "/c/Another.mkv"];
    v.sort_unstable_by(|a, b| crate::build::film_order(a, b));
    assert_eq!(v, ["/c/Another.mkv", "/Part.avi", "/b/Part 2.avi", "/z/part 2.avi", "/a/Part 10.avi"]);
}

/// Generated by crates/photo/tests/kinds.py. Every ending goes through a directory scan, then the actual cover job.
#[test]
#[ignore]
fn long_picture_names() {
    use crate::picture::{sources, Look, Seen};
    let dir = std::env::var_os("FT_PICTURES").unwrap();
    let mut tested = 0;
    for file in std::fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        let ext = path.extension().unwrap().to_str().unwrap();
        let c = Card::new(&[("/Music/1.mp3", tag("test", "", "album", 1))]);
        let cover = format!("/Music/cover.{}", ext.to_ascii_uppercase());
        c.mem.put(&cover, std::fs::read(&path).unwrap());
        let lib = scan(&c, &empty());
        let mut job = Look::new(&lib, sources(&lib, 0, &c), 128, 3 << 20);
        for step in 0..10_000 {
            match job.step(&c).unwrap() {
                Seen::Working if step < 9999 => continue,
                Seen::Picture(p) => {
                    assert_eq!((p.w, p.h), (128, 128), "{ext}");
                    tested += 1;
                    break;
                }
                _ => panic!("{ext}"),
            }
        }
    }
    assert!(tested >= 47);
    println!("covers: {tested}")
}

#[test]
fn companion_changes_invalidate_the_dependent_track() {
    let c = Card::new(&[]);
    let go = |old| finish(Scan::for_console(old, true), &c).unwrap();
    let path = "/Music/Play.txtp";
    let clip = "/Music/Clip.dfpwm";
    let length = |l: &Library| l.ms(l.by_path(path).expect("playlist in the library"));
    c.mem.put(path, b"Clip.dfpwm\n".to_vec());
    c.mem.put(clip, vec![0x53; 120_000]);
    c.mem.put("/Music/document.ott", b"PK\x03\x04document".to_vec());
    c.mem.put("/Music/foreign.ftm", b"FamiTracker Module\x01".to_vec());
    c.mem.put("/Music/only.wvc", b"wvpk".to_vec());
    let first = go(empty());
    assert_eq!((first.len(), length(&first), first.films().len()), (2, 20_000, 0));
    c.opened();
    let same = go(first.clone());
    assert!(Arc::ptr_eq(&same, &first));
    assert_eq!(c.opened(), 0);
    c.mem.put(clip, vec![0x53; 150_000]);
    let edited = go(first);
    assert_eq!(length(&edited), 25_000);
    assert!(c.opened() >= 3);
    c.mem.put(path, b"Child/Clip.dfpwm\n".to_vec());
    c.mem.put("/Music/Child/Clip.dfpwm", vec![0x53; 132_000]);
    let child = go(edited);
    assert_eq!(length(&child), 22_000);
    c.mem.put("/Music/Child/Clip.dfpwm", vec![0x53; 168_000]);
    let next = go(child);
    assert_eq!(length(&next), 28_000);
    c.mem.remove("/Music/Child/Clip.dfpwm").unwrap();
    assert_eq!(length(&go(next)), 0);
}
