// SPDX-License-Identifier: MIT
//! Files that are an album by themselves, looked at by the real reader.
use crate::fake::{finish, Card};
use crate::tests::{empty, load, same, store, verify};
use crate::{Library, Scan};
use ft_base::{Files, Mem};
use std::sync::Arc;

const SECTOR: usize = 2352;

fn scan(card: &Card, old: &Arc<Library>) -> Arc<Library> {
    let lib = finish(Scan::new(old.clone()), card).unwrap();
    verify(&lib);
    lib
}
/// Song, title, artist, album, seconds
fn songs(lib: &Library) -> Vec<String> {
    let of = |i| {
        let s = lib.song(i);
        format!("{} {}, {}, {}, {}", s.address(), s.title, s.artist, lib.album(s.album).name, s.ms / 1000)
    };
    (0..lib.len() as u32).map(of).collect()
}
/// Nothing has changed: the same library, and no file was opened.
fn still(card: &Card, lib: &Arc<Library>) {
    card.opened();
    assert!(Arc::ptr_eq(&scan(card, lib), lib));
    assert_eq!(card.opened(), 0);
}
const CUE: &str = "TITLE \"Record\"\nPERFORMER \"Band\"\nFILE \"old name.bin\" BINARY\n\
    TRACK 01 AUDIO\nTITLE \"One\"\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nPERFORMER \"Guest\"\nINDEX 00 00:02:00\nINDEX 01 00:03:00\n";

#[test]
fn a_sheet_and_the_disc_beside_it() {
    let c = Card::default();
    c.mem.put("/m/a.cue", CUE);
    // half of it is there
    let lib = scan(&c, &empty());
    assert_eq!(lib.len(), 0);
    c.mem.put("/m/a.bin", vec![1; 75 * 5 * SECTOR]);
    let lib = scan(&c, &lib);
    let two = ["/m/a.cue*1 One, Band, Record, 3", "/m/a.cue*2 Track 2, Guest, Record, 2"];
    assert_eq!(songs(&lib), two);
    assert_eq!(lib.albums(), 1);
    still(&c, &lib);
    let m = Mem::new();
    store(&m, &lib).unwrap();
    let back = Arc::new(load(&m).unwrap());
    assert!(same(&back, &lib));
    still(&c, &back);

    // the same disc once more, described for another program
    c.mem.put("/m/a.toc", "CD_DA\nTRACK AUDIO\nFILE \"a.bin\" 0 00:05:00\n");
    assert_eq!(songs(&scan(&c, &lib)), two);
    // another song beside it, and one with a sheet of its own
    c.mem.put("/m/b.au", {
        let mut au = b".snd".to_vec();
        au.extend([24, 88_200 * 4, 3, 44_100, 1].iter().flat_map(|x: &u32| x.to_be_bytes()));
        au.resize(24 + 88_200 * 4, 0);
        au
    });
    c.mem.put("/m/b.cue", "FILE b.au WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nINDEX 01 00:03:00\n");
    let lib = scan(&c, &lib);
    assert_eq!(&songs(&lib)[..2], two);
    assert_eq!((lib.len(), &lib.song(3).address()[..]), (4, "/m/b.au*2"));
    still(&c, &lib);
    // the disc is another one now, then it is gone, and the other description takes over
    c.mem.put("/m/a.bin", vec![1; 75 * 6 * SECTOR]);
    let lib = scan(&c, &lib);
    assert_eq!(lib.song(1).ms, 3_000);
    c.mem.remove("/m/a.cue").unwrap();
    let lib = scan(&c, &lib);
    assert_eq!(songs(&lib)[0], "/m/a.toc*1 Track 1, , a, 5");
    c.mem.remove("/m/a.toc").unwrap();
    assert_eq!(scan(&c, &lib).len(), 2);
}
#[test]
fn a_disc_in_one_file() {
    let c = Card::default();
    c.mem.put("/Games/Hero - The Second.chd", include_bytes!("../../media/tests/discs/cdfl.chd").to_vec());
    let lib = scan(&c, &empty());
    println!("{:?}", songs(&lib));
    assert!(lib.len() > 1);
    still(&c, &lib);
}
#[test]
fn what_has_no_music_is_opened_once() {
    let c = Card::default();
    let data = "FILE \"game.bin\" BINARY\nTRACK 01 MODE1/2352\nINDEX 01 00:00:00\n";
    c.mem.put("/a/game.cue", data);
    c.mem.put("/a/game.bin", vec![1; 75 * SECTOR]);
    c.mem.put("/a/bad.chd", vec![1; 700]);
    c.mem.put("/a/bad.nrg", vec![]);
    c.mem.put("/a/film.mpg", vec![1; 700]);
    let lib = scan(&c, &empty());
    assert_eq!((lib.len(), lib.films().len(), lib.film(0).unwrap().0, lib.film(1)), (0, 1, "/a/film.mpg", None));
    still(&c, &lib);
    let m = Mem::new();
    store(&m, &lib).unwrap();
    let back = Arc::new(load(&m).unwrap());
    assert_eq!(back.films().len(), 1);
    still(&c, &back);
    // another size, or somebody who wants to know
    c.mem.put("/a/bad.nrg", vec![1]);
    let lib = scan(&c, &lib);
    assert_eq!((lib.len(), c.opened()), (0, 1));
    let again = finish(Scan::new(lib.clone()).retry(), &c).unwrap();
    assert!(Arc::ptr_eq(&again, &lib) && c.opened() >= 3);
}
#[test]
fn a_file_that_knows_its_songs() {
    let c = Card::default();
    c.mem.put("/m/a.flac", include_bytes!("../../media/tests/chapters/a.flac").to_vec());
    c.mem.put("/m/talk.mp3", include_bytes!("../../media/tests/chapters/a.mp3").to_vec());
    let lib = scan(&c, &empty());
    let mut all = songs(&lib);
    all.sort();
    assert_eq!(
        all,
        [
            "/m/a.flac*1 One, Band, Record, 1",
            "/m/a.flac*2 둘, Guest, Record, 1",
            "/m/a.flac*3 Three, Band, Record, 1",
            "/m/talk.mp3*1 One, Band, Whole, 1",
            "/m/talk.mp3*2 둘, Band, Whole, 1",
            "/m/talk.mp3*3 Three, Band, Whole, 1"
        ]
    );
    let two = lib.song(lib.by_path("/m/a.flac*2").unwrap());
    assert_eq!((two.part, two.ms), (Some((75, Some(187))), 1493));
    still(&c, &lib);
    let m = Mem::new();
    store(&m, &lib).unwrap();
    let back = Arc::new(load(&m).unwrap());
    still(&c, &back);
    // a sheet beside it knows better, as long as it is there
    c.mem.put("/m/a.cue", "FILE a.wav WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nINDEX 01 00:02:00\n");
    let other = scan(&c, &back);
    assert_eq!((other.len(), other.by_path("/m/a.flac*3")), (5, None));
    still(&c, &other);
    c.mem.remove("/m/a.cue").unwrap();
    assert!(same(&scan(&c, &other), &scan(&c, &empty())));
    // something new in the folder leaves them as they are
    c.mem.put("/m/b.mp3", vec![1; 9]);
    c.opened();
    assert_eq!((scan(&c, &back).len(), c.opened()), (7, 1));
}
#[test]
fn a_packed_album() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../media/tests/packed");
    let c = Card::default();
    c.mem.put("/m/Band - Record.zip", std::fs::read(folder.join("album.zip")).unwrap());
    c.mem.put("/m/Comic.zip", std::fs::read(folder.join("comic.zip")).unwrap());
    let lib = scan(&c, &empty());
    let of = |n: usize, title: &str, s: u32| format!("/m/Band - Record.zip*{n} {title}, Band, Record, {s}");
    let all = songs(&lib);
    assert_eq!((all.len(), &all[0], &all[4]), (5, &of(1, "Two", 18), &of(5, "Last", 18)), "{all:?}");
    // what knows its own album stays in it
    assert_eq!((lib.albums(), lib.artists()), (2, 1));
    // the comic is not opened again
    still(&c, &lib);
    let m = Mem::new();
    store(&m, &lib).unwrap();
    let back = Arc::new(load(&m).unwrap());
    assert!(same(&back, &lib));
    still(&c, &back);
}
/// An album that nobody gets out stands among the songs, so that the owner hears why. One whose names are locked as well says
/// nothing about music.
#[test]
fn a_locked_album() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pack/tests/archives");
    let c = Card::default();
    for name in ["locked.7z", "ppmd.7z", "hidden.7z"] {
        c.mem.put(&format!("/m/{name}"), std::fs::read(folder.join(name)).unwrap());
    }
    // the same song with another tag before it: ID3v2.3, artist and genre
    let old = include_bytes!("../../media/tests/chapters/a.mp3");
    let mut song = b"ID3\x03\0\0\0\0\0\x1eTPE1\0\0\0\x05\0\0\0BandTCON\0\0\0\x05\0\0\0Rock".to_vec();
    let behind = 10 + old[6..10].iter().fold(0, |n, &b| n << 7 | b as usize);
    song.extend(&old[behind..]);
    c.mem.put("/m/a song.mp3", song);
    let lib = scan(&c, &empty());
    // nobody knows whose it is: it does not get what the first of the others has
    let of = |path: &str| {
        let s = lib.song(lib.by_path(path).unwrap());
        (s.artist, lib.genre(s.genres[0]).name)
    };
    assert_eq!([of("/m/ppmd.7z"), of("/m/a song.mp3")], [("", ""), ("Band", "Rock")]);
    let is: Vec<_> = (0..lib.len() as u32).map(|i| (lib.song(i).file, lib.song(i).title, lib.song(i).broken)).collect();
    assert_eq!(is, [("a song.mp3", "a song", false), ("locked.7z", "locked", true), ("ppmd.7z", "ppmd", true)]);
    still(&c, &lib);
}
/// Of a new card the names of packed songs are there at once, and in the end the same as if everything had been read in turn.
#[test]
fn packed_files_of_a_new_card() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../media/tests/packed");
    let c = Card::default();
    for f in std::fs::read_dir(folder).unwrap().map(|f| f.unwrap()) {
        for n in 0..3 {
            let name = f.file_name().into_string().unwrap();
            c.mem.put(&format!("/m{n}/{name}"), std::fs::read(f.path()).unwrap());
        }
    }
    let want = scan(&c, &empty());
    let mut s = Scan::new(empty()).in_parts();
    s.room = usize::MAX;
    let mut on_the_way = Vec::new();
    let last = loop {
        if let Some(lib) = s.step(&c).unwrap() {
            verify(&lib);
            if s.finished() {
                break lib;
            }
            on_the_way.push((lib.len(), lib.unread()));
        }
    };
    assert_eq!((on_the_way[0].1, last.unread()), (on_the_way[0].0, 0), "{on_the_way:?}");
    assert!(on_the_way[0].0 < last.len() && on_the_way.iter().any(|w| w.0 == last.len()), "{on_the_way:?}");
    assert!(same(&last, &want));
    // cut off in the middle, it goes on the next time
    let mut s = Scan::new(empty()).in_parts();
    s.room = usize::MAX;
    let half = loop {
        if let Some(lib) = s.step(&c).unwrap() {
            break lib;
        }
    };
    let new = scan(&c, &half);
    assert_eq!((songs(&new), &new.songs, new.unread()), (songs(&want), &want.songs, 0));
    still(&c, &new);
}
/// Move an unchanged card between models. Keep the old song's ordinal and
/// discover USF-only ZIP files that had been cached as containing no tracks.
#[test]
fn usf_packed_cache_moves_between_consoles() {
    fn stored(names: &[&str]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut rows = Vec::new();
        for name in names {
            let data = b"PSF!\0\0\0\0\0\0\0\0\0\0\0\0[TAG]length=5\n";
            let at = (out.len() as u32).to_le_bytes();
            let size = (data.len() as u32).to_le_bytes();
            let fields = [&[0; 16][..], &size, &size, &(name.len() as u16).to_le_bytes(), &[0; 2]].concat();
            out.extend([b"PK\x03\x04", &fields[2..], name.as_bytes(), data].concat());
            rows.extend([b"PK\x01\x02", &fields[..], &[0; 10], &at, name.as_bytes()].concat());
        }
        let at = (out.len() as u32).to_le_bytes();
        let len = (rows.len() as u32).to_le_bytes();
        let n = (names.len() as u16).to_le_bytes();
        out.extend(rows);
        out.extend([b"PK\x05\x06", &[0; 4][..], &n, &n, &len, &at, &[0; 2]].concat());
        out
    }
    let c = Card::default();
    c.mem.put("/m/only.zip", stored(&["One.USF"]));
    c.mem.put("/m/mixed.zip", stored(&["A.miniusf", "B.usflib", "Z.mp3"]));
    let mut lib = empty();
    for new in [false, false, true, true, false, true] {
        lib = finish(Scan::for_console(lib, new), &c).unwrap();
        let m = Mem::new();
        store(&m, &lib).unwrap();
        lib = Arc::new(load(&m).unwrap());
        assert!(lib.fits_console(new));
        assert_eq!(lib.fits_console(false), !new);
        assert_eq!(lib.len(), if new { 3 } else { 1 });
        let id = lib.by_path("/m/mixed.zip*1").unwrap();
        assert_eq!(lib.song(id).title, "Z");
        if new {
            assert!(lib.by_path("/m/mixed.zip*2").is_some());
            assert!(lib.by_path("/m/only.zip*1").is_some());
        }
    }
}

/// What an older program has found in packed files, or not, is looked at once more by this one.
#[test]
fn packed_files_in_an_older_index() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../media/tests/packed");
    let c = Card::default();
    for name in ["album.zip", "comic.zip"] {
        c.mem.put(&format!("/m/{name}"), std::fs::read(folder.join(name)).unwrap());
    }
    c.mem.put("/m/talk.mp3", include_bytes!("../../media/tests/chapters/a.mp3").to_vec());
    let lib = scan(&c, &empty());
    let (m, path) = (Mem::new(), "/3ds/Fliptune/library.ftl");
    store(&m, &lib).unwrap();
    let mut f = m.open(path).unwrap();
    let mut b = vec![0; f.len() as usize];
    f.read_full(0, &mut b).unwrap();
    let end = b.len() - crate::index::END;
    // Version 8 predates the extra console-capabilities word before the checksum.
    b.truncate(b.len() - 4);
    let sum = b.len() - 4;
    b[end + 4..end + 8].copy_from_slice(&8u32.to_le_bytes());
    let crc = ft_base::crc32(0, &b[end..sum]);
    b[sum..].copy_from_slice(&crc.to_le_bytes());
    m.put(path, b);
    let old = Arc::new(load(&m).unwrap());
    c.opened();
    let new = scan(&c, &old);
    assert_eq!(c.opened(), 2);
    assert!(same(&new, &lib));
    still(&c, &new);
}
