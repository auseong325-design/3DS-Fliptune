// SPDX-License-Identifier: MIT
//! Songs and lists in the tin: nothing is ever lost, and what comes back comes back to its place.
use ft_base::{moves, Date, Error, Files, Mem, Mortal, Res};
use ft_drawer::{store::*, tin};

const NOW: Date = Date { year: 2026, month: 12, day: 26, hour: 9, min: 0, sec: 0 };
const TIN: &str = "/3ds/Fliptune/Drawer/Trash";

fn throw(fs: &dyn Files, path: &str, words: bool) -> Res<Note> {
    let (n, mut m) = tin::enter(fs, (path, path), tin::song(path, "제목", "가수")?, words, NOW)?;
    while !m.step(fs)? {}
    Ok(n)
}
fn card() -> Mem {
    let m = Mem::new();
    m.put("/음악/밤/a.mp3", b"song");
    m.put("/음악/밤/a.lrc", b"words");
    m
}
fn tin(fs: &dyn Files) -> Vec<Note> {
    list(fs, "Trash").unwrap()
}
#[test]
fn there_and_back() {
    let m = card();
    throw(&m, "/음악/밤/a.mp3", true).unwrap();
    assert_eq!((m.size("/음악/밤/a.mp3"), m.size("/음악/밤/a.lrc")), (Err(Error::Missing), Err(Error::Missing)));
    let all = tin(&m);
    let n = &all[0];
    assert_eq!(
        (all.len(), n.kind, &*n.from, &*n.song.title, n.outside()),
        (1, Kind::Music, "/음악/밤/a.mp3", "제목", true)
    );
    // the place is taken by the words of another song
    m.put("/음악/밤/A.lrc", b"others");
    assert_eq!(restore(&m, n).unwrap().from, "/음악/밤/a 2.mp3");
    assert_eq!(m.read("/음악/밤/a 2.mp3", 9).unwrap(), b"song");
    assert_eq!(m.read("/음악/밤/a 2.lrc", 9).unwrap(), b"words");
    assert!(tin(&m).is_empty());
    // for good
    let n = throw(&m, "/음악/밤/a 2.mp3", true).unwrap();
    erase(&m, &n).unwrap();
    assert!(!m.paths().iter().any(|p| p.contains("song-")));
    // the folder is gone
    m.put("/x/y/b.flac", b"b");
    throw(&m, "/x/y/b.flac", false).unwrap();
    for dir in ["/x/y", "/x"] {
        m.remove(dir).unwrap();
    }
    restore(&m, &tin(&m)[0]).unwrap();
    assert_eq!(m.read("/x/y/b.flac", 9).unwrap(), b"b");
}
#[test]
fn names_as_long_as_a_card_takes() {
    let m = Mem::new();
    let path = format!("/{0}/{0}/{1}.mp3", "가".repeat(255), "🎵".repeat(125));
    m.put(&path, b"song");
    throw(&m, &path, false).unwrap();
    restore(&m, &tin(&m)[0]).unwrap();
    assert_eq!(m.read(&path, 9).unwrap(), b"song");
}
#[test]
fn what_is_from_outside_stays_until_somebody_takes_it() {
    let m = Mem::new();
    for i in 0..40 {
        m.put(&format!("/{i}.mp3"), b"song");
        throw(&m, &format!("/{i}.mp3"), true).unwrap();
        m.put(&format!("/3ds/Fliptune/Drawer/Mixtapes/{i}.m3u8"), b"tape");
        trash_tape(&m, &format!("{i}.m3u8"), "tape", NOW).unwrap();
    }
    let songs = tin(&m).iter().filter(|n| n.outside()).count();
    assert_eq!((songs, tin(&m).len()), (40, 70));
    // what is written of files that are not there goes with the next one
    m.remove(&format!("{TIN}/song-7.mp3")).unwrap();
    m.put("/x.mp3", b"x");
    assert_eq!(throw(&m, "/x.mp3", true).unwrap().file, "Trash/song-7.mp3");
    let ini = String::from_utf8(m.read(&format!("{TIN}/month.ini"), 1 << 20).unwrap()).unwrap();
    assert_eq!(ini.matches("song-7.mp3]").count(), 1);
    assert!(!ini.contains("from=/6.mp3") && ini.contains("from=/x.mp3") && ini.contains("from=/7.mp3"));
}
#[test]
fn a_cut_at_any_moment_loses_nothing() {
    let everywhere = |m: &Mem, what: &[u8]| m.paths().iter().filter(|p| m.read(p, 9).is_ok_and(|d| d == what)).count();
    for back in [false, true] {
        let mut whole = 0;
        for bytes in 0..5_000 {
            let m = card();
            let n = back.then(|| throw(&m, "/음악/밤/a.mp3", true).unwrap());
            let m = Mortal::new(m, bytes);
            let done = match &n {
                Some(n) => restore(&m, n).is_ok(),
                None => throw(&m, "/음악/밤/a.mp3", true).is_ok(),
            };
            let m = &m.card;
            moves::recover(m).unwrap();
            let there = tin(m);
            assert_eq!((everywhere(m, b"song"), everywhere(m, b"words")), (1, 1), "{back} {bytes}");
            let (home, words) = (m.size("/음악/밤/a.mp3").is_ok(), m.size("/음악/밤/a.lrc").is_ok());
            assert_eq!((home, words), (there.is_empty(), there.is_empty()), "{back} {bytes}");
            assert!(there.iter().all(|n| n.from == "/음악/밤/a.mp3" && n.kind == Kind::Music));
            assert!(!done || home == back);
            whole += done as u32;
            if whole > 3 {
                break;
            }
        }
        assert!(whole > 3);
    }
}

#[test]
fn retry_after_replay_does_not_publish_a_second_restore() {
    let m = card();
    let n = throw(&m, "/음악/밤/a.mp3", true).unwrap();
    restore(&m, &n).unwrap();
    assert_eq!(restore(&m, &n), Err(Error::Missing));
    assert_eq!(m.size("/3ds/Fliptune/moves"), Err(Error::Missing));
}
