// SPDX-License-Identifier: MIT
//! What the DSi edition 1.0.0 left on the same card. Read only, never written; damaged things count as not there.
//!
//! `/_dsimusic/*.dat` and `/_dsimusic.cfg` are records: `#DSM1 llllllll cccccccc` and a line end (length and CRC-32 of what
//! follows, in capital hex). While it saves, the DSi edition keeps the new one in `.tmp` and the one before in `.bak`.
//! `favorites.dat` and `recent.dat` hold M3U8 text, `_dsimusic.cfg` lines like `path=sd:/a.mp3` and `queue.dat` a list with
//! numbers in front:
//!   `DSQ2`, how many (u32), bytes behind these 16 (u32), 1 if there is a side table (u32);
//!   for every song: its name, counted from the beginning of the text (u32), which song is played at this place (u16),
//!   at which place this song is played (u16);
//!   the side table, 24 bytes for every song: the first and the last CD frame (u32 each, 1/75 s) if it is a part of a
//!   file, both 0 if not; title, artist, album, number;
//!   text: names that end with a zero. The first one is the beginning of all paths, often empty.
//!
//! A file with several songs (NSF, GBS) has a number behind each path, from 1: `sd:/a.nsf*3`, as in this library.
use crate::lists::{inside, numbered, path};
use crate::mark;
use alloc::{collections::BTreeSet, format, string::String, vec::Vec};
use ft_base::{crc32, Error, Files, Rd, Res};

const DIR: &str = "/_dsimusic";
const HEAD: usize = 24;
/// The DSi edition allows 4 MB. This is enough for a queue of more than 10,000 songs, and the old 3DS has to hold it.
const LIMIT: usize = 2 << 20;
/// Bytes of a path at most, there
const LONGEST: usize = 512;

/// All paths begin at the root of this card.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Found {
    /// In the order in which they were chosen
    pub favourites: Vec<String>,
    /// Path, seconds from the beginning of the file, or of the song when the path has a number
    pub last: Option<(String, u32)>,
    pub lists: Vec<String>,
    /// Heard, the newest first
    pub recent: Vec<String>,
    /// What was playing: the songs in the order of playing, and the place of `last` among them. Songs that are parts of one
    /// file are that file once. Empty if there was no queue of its own, only a folder.
    pub queue: (Vec<String>, usize),
}
pub fn look(files: &dyn Files) -> Found {
    let cfg = record(files, "/_dsimusic.cfg", 0).or_else(|_| old_config(files)).unwrap_or_default();
    let cfg = String::from_utf8_lossy(&cfg);
    let value = |key: &str| cfg.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
    let number = |key| value(key).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let (sum, track, ms) = (number("queue_crc"), number("queue_track") as usize, number("pos_ms") as u64);
    let mut last = value("path").and_then(|text| Some((Song::new(text, None)?.path, (ms / 1000) as u32)));
    let mut queue = (Vec::new(), 0);
    if let (true, Some((now, secs))) = (sum > 0, &mut last) {
        let songs = record(files, "/_dsimusic/queue.dat", sum).and_then(|d| songs_of(&d)).unwrap_or_default();
        // the queue belongs to these settings only if the song is where they say
        if let Some(song) = songs.get(track).filter(|s| s.path == *now) {
            if let Some(first @ 1..) = song.part {
                // the DSi edition counts from where the part begins
                *secs = ((ms + first as u64 * 1000 / 75) / 1000) as u32;
            }
            queue = whole(songs, track);
        } else {
            // A position from another queue may be relative to a different part of the file.
            last = None;
        }
    }
    let once = |name, most| {
        let all = record(files, &format!("{DIR}/{name}.dat"), 0).map(|d| paths(&d)).unwrap_or_default();
        all.into_iter().take(most).fold(Vec::new(), |mut v, s| {
            if !v.contains(&s.path) {
                v.push(s.path);
            }
            v
        })
    };
    Found {
        favourites: once("favorites", 1024),
        last,
        lists: lists(files).unwrap_or_default(),
        recent: once("recent", 64),
        queue,
    }
}
pub(crate) fn lists(files: &dyn Files) -> Res<Vec<String>> {
    inside(files, DIR, &["m3u8", "m3u"])
}
/// The contents of the newest whole record; the one with the checksum `sum` if that is not 0.
fn record(files: &dyn Files, path: &str, sum: u32) -> Res<Vec<u8>> {
    let read = |end: &str| {
        let mut d = files.read(&format!("{path}{end}"), HEAD + LIMIT)?;
        let hex = |at: usize| {
            let s = d.get(at..at + 8).and_then(|s| core::str::from_utf8(s).ok());
            s.and_then(|s| u32::from_str_radix(s, 16).ok()).ok_or(Error::Bad("record: number"))
        };
        let (len, crc) = (hex(6)?, hex(15)?);
        if !d.starts_with(b"#DSM1 ") || d.len() as u64 != HEAD as u64 + len as u64 || crc32(0, &d[HEAD..]) != crc {
            return Err(Error::Bad("record"));
        }
        if sum != 0 && sum != crc {
            return Err(Error::Bad("another record"));
        }
        d.drain(..HEAD);
        Ok(d)
    };
    read("").or_else(|_| read(".tmp")).or_else(|_| read(".bak"))
}
/// The first versions wrote the settings without a head.
fn old_config(files: &dyn Files) -> Res<Vec<u8>> {
    files
        .read("/_dsimusic.cfg", 4096)
        .and_then(|d| d.starts_with(b"volume=").then_some(d).ok_or(Error::Bad("settings")))
}
struct Song {
    path: String,
    /// Where it begins, in CD frames, if it is only a part of the file and has no number
    part: Option<u32>,
}
impl Song {
    fn new(text: &str, part: Option<u32>) -> Option<Song> {
        let (file, number) = numbered(text);
        let mut path = path(file, "/")?;
        if number > 0 {
            path += &format!("*{number}");
        }
        Some(Song { path, part })
    }
}
/// Files instead of parts of files: one that is there in parts stays where the present part `now` is, or else its first.
fn whole(songs: Vec<Song>, now: usize) -> (Vec<String>, usize) {
    let (mut all, mut place, mut seen) = (Vec::new(), 0, BTreeSet::new());
    seen.extend(songs.get(now).filter(|s| s.part.is_some()).map(|s| mark(&s.path)));
    for (i, s) in songs.into_iter().enumerate() {
        if i == now {
            place = all.len();
        } else if s.part.is_some() && !seen.insert(mark(&s.path)) {
            continue;
        }
        all.push(s.path);
    }
    (all, place)
}
/// The songs of M3U8 text
fn paths(data: &[u8]) -> Vec<Song> {
    let (text, mut part, mut all) = (String::from_utf8_lossy(data), None, Vec::new());
    for l in text.lines() {
        if let Some(range) = l.strip_prefix("#DSI-CUE:") {
            part = range.split(',').next().and_then(|first| first.parse().ok());
        } else if !l.is_empty() && !l.starts_with('#') {
            all.extend(Song::new(l, part.take()));
        }
    }
    all
}
fn songs_of(data: &[u8]) -> Res<Vec<Song>> {
    let mut r = Rd::new(data);
    if r.array()? != *b"DSQ2" {
        return Ok(paths(data));
    }
    let (count, bytes, side) = (r.u32le()? as usize, r.u32le()? as usize, r.u32le()? as usize);
    if bytes != r.left() || count > 0xFFFF || side > 1 {
        return Err(Error::Bad("queue: counts"));
    }
    let table = r.take(count * 8)?;
    let parts = r.take(count * side * 24)?;
    let text = r.take(r.left())?;
    let name = |at: usize| {
        let s = text.get(at..).ok_or(Error::Short)?;
        let end = s.iter().take(LONGEST).position(|&b| b == 0).ok_or(Error::Bad("queue: name"))?;
        core::str::from_utf8(&s[..end]).map_err(|_| Error::Bad("queue: letters"))
    };
    let row = |i: usize| Rd::new(table.get(i * 8..).unwrap_or(&[]));
    let part = |song: usize| {
        let mut r = Rd::new(parts.get(song * 24..)?);
        let (first, end) = (r.u32le().ok()?, r.u32le().ok()?);
        (first > 0 || end > 0).then_some(first)
    };
    let first = name(0)?;
    let mut all = Vec::new();
    for i in 0..count {
        let mut here = row(i);
        here.skip(4)?;
        let song = here.u16le()? as usize;
        let name = name(row(song).u32le()? as usize)?;
        all.push(Song::new(&format!("{first}{name}"), part(song)).ok_or(Error::Bad("queue: path"))?);
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::{Mem, Rng, Wr};

    fn dsm(data: &[u8]) -> Vec<u8> {
        let mut v = format!("#DSM1 {:08X} {:08X}\n", data.len(), crc32(0, data)).into_bytes();
        v.extend_from_slice(data);
        v
    }
    /// Songs by place in the text, and which of them is played when
    fn dsq(first: &str, songs: &[&str], order: &[u16], side: bool) -> Vec<u8> {
        dsq_of(first, songs, order, side.then_some(&vec![(0, 0); songs.len()]))
    }
    /// The same, `parts` are the first and the last CD frame of every song
    fn dsq_of(first: &str, songs: &[&str], order: &[u16], parts: Option<&Vec<(u32, u32)>>) -> Vec<u8> {
        let mut text = format!("{first}\0").into_bytes();
        let mut table = Wr::new();
        for (i, s) in songs.iter().enumerate() {
            let place = order.iter().position(|&o| o as usize == i).unwrap() as u16;
            table.u32(text.len() as u32).u16(order[i]).u16(place);
            text.extend_from_slice(format!("{s}\0").as_bytes());
        }
        for &(first, end) in parts.into_iter().flatten() {
            table.u32(first).u32(end).bytes(&[7; 16]);
        }
        let mut w = Wr::new();
        w.bytes(b"DSQ2")
            .u32(songs.len() as u32)
            .u32((table.data.len() + text.len()) as u32)
            .u32(parts.is_some() as u32);
        w.bytes(&table.data).bytes(&text);
        w.data
    }
    fn config(path: &str, sum: u32, track: u32) -> Vec<u8> {
        format!(
            "volume=-3\ntheme_id=bright\nqueue_crc={sum}\nqueue_track={track}\npath={path}\npos_ms=61999\nenglish=0\n"
        )
        .into()
    }
    fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|&s| s.into()).collect()
    }
    fn card() -> Mem {
        let m = Mem::new();
        let stars = "#EXTM3U\n#EXTINF:-1,봄날\n#EXTART:누구\n#DSI-TRACK:3\nsd:/music/봄날.mp3\n#DSI-CUE:0,75\nsd:/b.flac\n#DSI-CUE:75,0\nsd:/b.flac\n";
        m.put("/_dsimusic/favorites.dat", dsm(stars.as_bytes()));
        m.put("/_dsimusic/recent.dat", dsm(b"#EXTM3U\nfat:/c.mp3\nsd:/b.flac\n"));
        m.put("/_dsimusic/DSi-0001.m3u8", "x");
        m.put("/_dsimusic/themes/x.m3u8", "x");
        let queue = dsq("sd:/m/", &["a.mp3", "b.mp3", "c.mp3"], &[2, 0, 1], false);
        m.put("/_dsimusic.cfg", dsm(&config("sd:/m/b.mp3", crc32(0, &queue), 2)));
        m.put("/_dsimusic/queue.dat", dsm(&queue));
        m
    }

    #[test]
    fn everything_there_is() {
        let m = card();
        let all = Found {
            favourites: strings(&["/music/봄날.mp3", "/b.flac"]),
            last: Some(("/m/b.mp3".into(), 61)),
            lists: strings(&["/_dsimusic/DSi-0001.m3u8"]),
            recent: strings(&["/c.mp3", "/b.flac"]),
            queue: (strings(&["/m/c.mp3", "/m/a.mp3", "/m/b.mp3"]), 2),
        };
        assert_eq!(look(&m), all);
        assert_eq!(look(&Mem::new()), Found::default());
        // a side table; a queue as text, as the first versions had it; a queue that does not belong to the settings
        let songs = &["sd:/a.mp3", "sd:/b.mp3"];
        let text = b"#EXTM3U\nsd:/a.mp3\nsd:/b.mp3\n".to_vec();
        for (queue, track, n) in
            [(dsq("", songs, &[0, 1], true), 1, 2), (text, 1, 2), (dsq("", songs, &[1, 0], false), 1, 0)]
        {
            m.put("/_dsimusic.cfg", dsm(&config("sd:/b.mp3", crc32(0, &queue), track)));
            m.put("/_dsimusic/queue.dat", dsm(&queue));
            let found = look(&m);
            assert_eq!((found.queue.0.len(), found.last), (n, (n > 0).then(|| ("/b.mp3".into(), 61))));
        }
        m.put("/_dsimusic.cfg", config("sd:/b.mp3", 0, 0));
        assert_eq!(look(&m).last, Some(("/b.mp3".into(), 61)));
    }
    #[test]
    fn an_album_in_one_file_is_one_song() {
        let m = card();
        // four parts of one file between two other songs, the third part is playing
        let songs = ["sd:/a.mp3", "sd:/live.flac", "sd:/live.flac", "sd:/live.flac", "sd:/live.flac", "sd:/z.mp3"];
        let parts = vec![(0, 0), (0, 750), (750, 1575), (1575, 9000), (9000, 0), (0, 0)];
        let text: String = songs.iter().zip(&parts).map(|(s, p)| format!("#DSI-CUE:{},{}\n{s}\n", p.0, p.1)).collect();
        let text = text.replace("#DSI-CUE:0,0\n", "");
        for (queue, track, want, place) in [
            (dsq_of("", &songs, &[0, 1, 2, 3, 4, 5], Some(&parts)), 3, &["/a.mp3", "/live.flac", "/z.mp3"][..], 1),
            (dsq_of("", &songs, &[1, 5, 3, 0, 2, 4], Some(&parts)), 2, &["/z.mp3", "/live.flac", "/a.mp3"], 1),
            (text.into_bytes(), 3, &["/a.mp3", "/live.flac", "/z.mp3"], 1),
        ] {
            m.put("/_dsimusic.cfg", dsm(&config("sd:/live.flac", crc32(0, &queue), track)));
            m.put("/_dsimusic/queue.dat", dsm(&queue));
            let found = look(&m);
            assert_eq!(found.queue, (strings(want), place));
            // 21 seconds before this part, 61.999 seconds of it
            assert_eq!(found.last, Some(("/live.flac".into(), 82)));
        }
        // songs out of one file have numbers
        let queue = dsq("sd:/", &["a.nsf*1", "a.nsf*2", "a.nsf*3", "b.mp3"], &[0, 1, 2, 3], false);
        m.put("/_dsimusic.cfg", dsm(&config("sd:/a.nsf*2", crc32(0, &queue), 1)));
        m.put("/_dsimusic/queue.dat", dsm(&queue));
        m.put("/_dsimusic/favorites.dat", dsm(b"sd:/a.nsf*7\nsd:/a.nsf*8\n"));
        let found = look(&m);
        assert_eq!(
            (found.queue, found.last),
            ((strings(&["/a.nsf*1", "/a.nsf*2", "/a.nsf*3", "/b.mp3"]), 1), Some(("/a.nsf*2".into(), 61)))
        );
        assert_eq!(found.favourites, ["/a.nsf*7", "/a.nsf*8"]);
        // Keep intentional repeats of the same complete song.
        let queue = dsq("", &["sd:/a.mp3", "sd:/b.mp3", "sd:/a.mp3"], &[0, 1, 2], true);
        m.put("/_dsimusic.cfg", dsm(&config("sd:/a.mp3", crc32(0, &queue), 2)));
        m.put("/_dsimusic/queue.dat", dsm(&queue));
        assert_eq!(look(&m).queue, (strings(&["/a.mp3", "/b.mp3", "/a.mp3"]), 2));
    }
    #[test]
    fn large_queues() {
        // as the DSi edition writes 9,000 songs of its library, without the titles
        let songs: Vec<String> = (0..9_000)
            .map(|i| {
                format!("sd:/음악/어떤 가수의 이름 {}/어떤 앨범의 이름 {}/{:02} 노래 제목.mp3", i / 80, i / 10, i % 10)
            })
            .collect();
        let refs: Vec<&str> = songs.iter().map(|s| &**s).collect();
        let order: Vec<u16> = (0..9_000).collect();
        let queue = dsq("", &refs, &order, true);
        assert!(queue.len() > 1 << 20);
        let m = card();
        m.put("/_dsimusic.cfg", dsm(&config(&songs[8_999], crc32(0, &queue), 8_999)));
        m.put("/_dsimusic/queue.dat", dsm(&queue));
        let found = look(&m).queue;
        assert_eq!((found.0.len(), found.1), (9_000, 8_999));
        // many songs with one name that never ends: nothing but damage
        let long = "x".repeat(700_000);
        let mut w = Wr::new();
        w.bytes(b"DSQ2").u32(20_000).u32(160_000 + 1 + 700_001).u32(0);
        (0..20_000u16).for_each(|i| _ = w.u32(1).u16(i).u16(i));
        w.u8(0).bytes(long.as_bytes()).u8(0);
        assert!(songs_of(&w.data).is_err());
    }
    #[test]
    fn the_other_copies() {
        let m = card();
        let good = m.read("/_dsimusic/favorites.dat", LIMIT).unwrap();
        m.put("/_dsimusic/favorites.dat", &good[..good.len() - 1]);
        assert!(look(&m).favourites.is_empty());
        m.put("/_dsimusic/favorites.dat.bak", dsm(b"sd:/old.mp3\n"));
        assert_eq!(look(&m).favourites, ["/old.mp3"]);
        m.put("/_dsimusic/favorites.dat.tmp", good);
        assert_eq!(look(&m).favourites.len(), 2);
        // the settings are older than the queue: they belong to the copy
        let old = m.read("/_dsimusic/queue.dat", LIMIT).unwrap();
        m.put("/_dsimusic/queue.dat.bak", old);
        m.put("/_dsimusic/queue.dat", dsm(&dsq("", &["sd:/z.mp3"], &[0], false)));
        assert_eq!(look(&m).queue.0.len(), 3);
    }
    #[test]
    fn damage_is_nothing() {
        let good = look(&card());
        let queue = dsq("sd:/m/", &["a.mp3", "봄.mp3"], &[1, 0], true);
        let mut r = Rng::new(4);
        for _ in 0..3_000 {
            let m = card();
            let files = ["/_dsimusic/favorites.dat", "/_dsimusic/recent.dat", "/_dsimusic/queue.dat", "/_dsimusic.cfg"];
            let file = files[r.below(4) as usize];
            let mut v = m.read(file, LIMIT).unwrap();
            let i = r.below(v.len() as u32) as usize;
            if r.below(4) == 0 {
                v.truncate(i);
            } else {
                v[i] ^= 1 << r.below(8);
            }
            m.put(file, v);
            let found = look(&m);
            assert!(found.favourites == good.favourites || found.favourites.is_empty());
            assert!(found.recent == good.recent || found.recent.is_empty());
            assert!(found.queue == good.queue || found.queue == (vec![], 0));
            assert!(found.last == good.last || found.last.is_none());
            // the same behind the checksum
            let mut v = queue.clone();
            for _ in 0..1 + r.below(3) {
                v[r.below(queue.len() as u32) as usize] = r.next() as u8;
            }
            let _ = songs_of(&v);
            let _ = songs_of(&v[..i.min(v.len())]);
        }
    }
}
