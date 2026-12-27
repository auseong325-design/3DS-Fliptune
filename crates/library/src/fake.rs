// SPDX-License-Identifier: MIT
//! Cards made up for tests. The songs are small texts instead of sound, and somebody counts how many are opened.
use crate::scan::Reader;
use crate::{Library, Scan};
use ft_base::{Entry, Error, Files, Mem, Res, Rng, Source};
use ft_media::{Codec, Info, Piece, Place, Wrapping};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::{ops::Add, sync::Arc};

/// What a made-up song says about itself. An empty name is not written in the file.
#[derive(Clone, Copy, Default)]
pub struct Tag<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
    pub by: &'a str,
    pub track: u16,
    pub disc: u8,
    pub year: u16,
    pub compilation: bool,
    /// No picture in it; all others have one
    pub bare: bool,
    /// Not written in the file when it is empty, as in the songs that older indexes were made of
    pub genre: &'a str,
}
impl Tag<'_> {
    pub fn file(&self) -> Vec<u8> {
        let Tag { title, artist, album, by, track, disc, year, compilation, bare, genre } = self;
        format!("{title}|{artist}|{album}|{by}|{track}|{disc}|{year}|{}", *compilation as u8 + 2 * *bare as u8)
            .add(&if genre.is_empty() { String::new() } else { format!("|{genre}") })
            .into_bytes()
    }
}
pub fn reader() -> Reader {
    Reader { playable: |ext| matches!(ext, "mp3" | "flac" | "m4a" | "ogg" | "mp4"), probe }
}
fn probe(src: &mut dyn Source, _name: &str) -> Res<Info> {
    let mut b = vec![0; src.len() as usize];
    src.read_full(0, &mut b)?;
    let s = std::str::from_utf8(&b).map_err(|_| Error::Bad("made-up song"))?;
    let mut f: Vec<&str> = s.split('|').collect();
    let genre = if f.len() == 9 { f.pop() } else { None };
    let &[title, artist, album, by, track, disc, year, signs] = &f[..] else {
        return Err(Error::Bad("made-up song"));
    };
    let mut i = Info::default();
    // `夏^なつ`: and how it is read
    let names = [
        (title, &mut i.title, &mut i.said.title),
        (artist, &mut i.artist, &mut i.said.artist),
        (album, &mut i.album, &mut i.said.album),
        (by, &mut i.album_artist, &mut i.said.album_artist),
    ];
    for (s, name, said) in names {
        let (n, how) = s.split_once('^').unwrap_or((s, ""));
        (*name, *said) = (n.into(), how.into());
    }
    i.genre = genre.unwrap_or("").into();
    (i.track, i.disc, i.year) = (track.parse().unwrap(), disc.parse().unwrap(), year.parse().unwrap());
    (i.ms, i.rate, i.codec, i.kbps) = (1000 * s.len() as u32, 44_100, Some(Codec::Mp3), 192);
    let signs: u8 = signs.parse().unwrap();
    (i.channels, i.bits, i.compilation) = (2, 16, signs & 1 != 0);
    i.film = signs & 4 != 0;
    i.gain.track = (i.track % 3 == 1).then_some(-(i.track as i16) * 10);
    i.gain.album_peak = i.track * 7;
    let len = if signs & 2 == 0 { s.len() as u32 } else { 0 };
    i.cover = Place { at: 128, len, kind: Wrapping::Unsync };
    // several songs in one file: `One+Two+`, the last one without a name
    if title.contains('+') {
        let piece = |(k, title): (usize, &str)| Piece { title: title.into(), ms: 1000 * (k as u32 + 1) };
        i.pieces = title.split('+').enumerate().map(piece).collect();
    }
    i.lyrics = Place { at: 4096, len: i.track as u32, kind: Wrapping::Id3Text };
    Ok(i)
}

/// A card that counts, and in which folders can be broken.
#[derive(Default)]
pub struct Card {
    pub mem: Mem,
    pub opened: AtomicU32,
    pub bad_folders: Vec<String>,
    pub pages: Option<Arc<AtomicU32>>,
}
struct Pages {
    rows: std::vec::IntoIter<(String, bool, u64)>,
    read: Arc<AtomicU32>,
    bad: bool,
}
impl ft_base::files::Directory for Pages {
    fn page(&mut self, each: &mut dyn FnMut(Entry) -> bool) -> Res<bool> {
        self.read.fetch_add(1, Relaxed);
        if self.rows.len() == 0 {
            return Ok(false);
        }
        for (name, dir, size) in self.rows.by_ref().take(32) {
            if !each(Entry { name: &name, dir, size }) {
                return Ok(false);
            }
        }
        if self.bad {
            return Err(Error::Io(5));
        }
        Ok(true)
    }
}
impl Card {
    pub fn new(songs: &[(&str, Tag)]) -> Card {
        let c = Card::default();
        for (path, tag) in songs {
            c.mem.put(path, tag.file());
        }
        c
    }
    /// How many files were opened since the last question
    pub fn opened(&self) -> u32 {
        self.opened.swap(0, Relaxed)
    }
}
impl Files for Card {
    fn directory(&self, dir: &str) -> Res<Option<Box<dyn ft_base::files::Directory>>> {
        let Some(read) = self.pages.clone() else { return Ok(None) };
        let mut rows = Vec::new();
        self.mem.list(dir, &mut |e| {
            rows.push((e.name.to_string(), e.dir, e.size));
            true
        })?;
        let bad = self.bad_folders.iter().any(|d| d == dir);
        Ok(Some(Box::new(Pages { rows: rows.into_iter(), read, bad })))
    }
    fn open(&self, path: &str) -> Res<Box<dyn Source>> {
        self.opened.fetch_add(1, Relaxed);
        self.mem.open(path)
    }
    fn list(&self, dir: &str, each: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        if self.bad_folders.iter().any(|d| d == dir) {
            // it breaks off in the middle
            let mut left = 2;
            self.mem.list(dir, &mut |e| {
                left -= 1;
                each(e) && left > 0
            })?;
            return Err(Error::Io(5));
        }
        self.mem.list(dir, each)
    }
    fn size(&self, path: &str) -> Res<u64> {
        self.mem.size(path)
    }
    fn write(&self, path: &str, data: &[u8]) -> Res<()> {
        self.mem.write(path, data)
    }
    fn write_at(&self, path: &str, at: u64, data: &[u8]) -> Res<()> {
        self.mem.write_at(path, at, data)
    }
    fn remove(&self, path: &str) -> Res<()> {
        self.mem.remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Res<()> {
        self.mem.rename(from, to)
    }
    fn make_dir(&self, path: &str) -> Res<()> {
        self.mem.make_dir(path)
    }
}

/// Runs a scan to its end.
pub fn finish(mut s: Scan, card: &dyn Files) -> Res<Arc<Library>> {
    loop {
        if let Some(lib) = s.step(card)? {
            if s.finished() {
                return Ok(lib);
            }
        }
    }
}
pub fn scan(card: &dyn Files, old: &Arc<Library>) -> Arc<Library> {
    finish(Scan::with(old.clone(), reader()), card).unwrap()
}
/// A library of these songs: path, title, artist, album.
pub fn library(songs: &[(&str, &str, &str, &str)]) -> Library {
    let songs: Vec<_> = songs
        .iter()
        .map(|&(path, title, artist, album)| (path, Tag { title, artist, album, ..Tag::default() }))
        .collect();
    Arc::into_inner(scan(&Card::new(&songs), &Arc::new(Library::empty()))).unwrap()
}

const KOREAN: &str =
    "가거고구그기나너노누느니다더도두드디라러로루르리마머모무미바버보부비사서소수스시아어오우으이자저조주지차처초추치\
    하허호후희봄밤별달꿈길강산꽃눈빛손말숲섬집방";
const JAPANESE: &str =
    "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわん夜空花月星海";
const ENGLISH: [&str; 40] = [
    "love", "night", "blue", "river", "The", "home", "summer", "of", "rain", "city", "light", "Dance", "with", "me",
    "tonight", "heart", "Golden", "road", "never", "again", "little", "star", "Moon", "in", "the", "window", "song",
    "for", "you", "Away", "stone", "winter", "Dream", "last", "train", "ocean", "Electric", "garden", "2", "one",
];
const GENRES: [&str; 9] = ["Rock", "", "rock", "K-Pop; Ballad", "재즈", "R&B/Soul", "ROCK; Rock", "Ballad", "rock"];
fn words(r: &mut Rng, language: u32) -> String {
    let mut s = String::new();
    let many = 1 + r.below(4);
    for i in 0..many {
        if i > 0 {
            s.push(' ');
        }
        match language {
            0..=4 => {
                let letters: Vec<char> = KOREAN.chars().filter(|c| !c.is_whitespace()).collect();
                (0..1 + r.below(4)).for_each(|_| s.push(letters[r.below(letters.len() as u32) as usize]));
            }
            5 => {
                let letters: Vec<char> = JAPANESE.chars().collect();
                (0..2 + r.below(4)).for_each(|_| s.push(letters[r.below(letters.len() as u32) as usize]));
            }
            _ => {
                s.push_str(ENGLISH[r.below(40) as usize]);
                s.push_str(["", "", "s", "ing"][r.below(4) as usize]);
            }
        }
    }
    s
}
/// A card with `n` songs: albums in folders of artists, albums of two discs, compilations, one large folder of single
/// songs, songs without tags; Korean, English, Japanese.
pub fn card(n: usize, seed: u32) -> Card {
    let (card, mut r, mut left) = (Card::default(), Rng::new(seed), n);
    let artists: Vec<(u32, String)> = (0..n / 40 + 3)
        .map(|i| {
            let language = r.below(10);
            (language, format!("{}{}", words(&mut r, language), ["", " 밴드", " Band"][i % 3]))
        })
        .collect();
    while left > 0 {
        let (language, artist) = &artists[r.below(artists.len() as u32) as usize];
        let (kind, year) = (r.below(20), 1970 + r.below(56) as u16);
        let album = format!("{} {}", words(&mut r, *language), r.below(n as u32));
        let many = (6 + r.below(12) as usize).min(left);
        left -= many;
        let discs = if kind == 0 { 2 } else { 1 };
        for i in 0..many {
            let title = words(&mut r, *language);
            let (disc, track) = (1 + i * discs / many, 1 + i as u16);
            let guest = &artists[r.below(artists.len() as u32) as usize].1;
            let mut t = Tag { title: &title, artist, album: &album, track, year, ..Tag::default() };
            let ext = if r.below(5) == 0 { "flac" } else { "mp3" };
            let safe = |s: &str| s.replace(['?', ':', '"'], "");
            let (top, name) = (["/Music", "/음악", "/Music/가요"][kind as usize % 3], safe(&title));
            let path = match kind {
                0 => format!("{top}/{artist}/{album}/CD{disc}/{track:02} {name}.{ext}"),
                1 | 2 => {
                    t.artist = guest;
                    format!("{top}/Various/{album}/{track:02}. {guest} - {name}.{ext}")
                }
                3 => {
                    t = Tag::default();
                    format!("{top}/{artist}/{album}/{track:02} - {name}.{ext}")
                }
                4..=6 => {
                    t.track = 0;
                    format!("/Download/{artist} - {name} {}.{ext}", left + i)
                }
                7 => {
                    t.by = artist;
                    t.artist = guest;
                    format!("{top}/old/copy/of/a/deep/folder/{artist}/{year} {album}/{track} {name}.{ext}")
                }
                _ => format!("{top}/{artist}/{album}/{track:02} - {name}.{ext}"),
            };
            if !t.album.is_empty() {
                t.genre = GENRES[(left + i / 5) % 9];
            }
            card.mem.put(&path, t.file());
            if i == 0 && kind > 6 {
                card.mem.put(&format!("{}/cover.jpg", ft_base::files::folder(&path)), vec![0; 9]);
            }
        }
    }
    card.mem.put("/Nintendo 3DS/private/sound.mp3", vec![1]);
    card.mem.put("/README.txt", vec![1]);
    card.mem.put("/Music/lists/여름.m3u8", vec![1]);
    card
}
