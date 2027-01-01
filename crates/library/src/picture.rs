// SPDX-License-Identifier: MIT
//! Where the picture of an album is, and reading it.
use crate::covers::{Colours, SIZE};
use crate::table::{NONE, UNREAD};
use crate::Library;
use alloc::{string::String, vec::Vec};
use ft_base::files::{join, name, stem};
use ft_base::{Error, Files, Res};
use ft_image::{colours, print, tile, Fit, Picture};
use ft_media::{at_place, Place};
use ft_text::fold::fold;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    Song(u32),
    File(String),
}
/// Where the picture of an album is: inside one of its songs, or beside them (`cover`, `folder`, `front`, `album`, or the only
/// picture of the folder). Song first. The scan has noted the pictures, so the card is not needed.
/// Songs that name no album are together only because they lie in one folder: the picture in one of them is its own, and stands
/// for all of them only when most have one.
pub fn sources(lib: &Library, album: u32, _files: &dyn Files) -> Vec<Origin> {
    let a = lib.album(album);
    let inside = a.songs.iter().filter(|&&s| lib.song(s).cover.len > 0);
    let named = a.songs.iter().any(|&s| lib.songs[s as usize].album_name != NONE);
    let theirs = named || 2 * inside.clone().count() > a.songs.len();
    let mut all: Vec<_> = inside.take(if theirs { 2 } else { 0 }).map(|&s| Origin::Song(s)).collect();
    let mut dirs = Vec::new();
    for &s in a.songs {
        let d = lib.song(s).folder;
        if !dirs.contains(&d) && dirs.len() < 9 {
            dirs.push(d);
        }
    }
    // `Album/CD1` and `Album/CD2`: the picture is often above them
    for i in 0..dirs.len() {
        let d = lib.folder(dirs[i]);
        if let Some(up) = d.parent.filter(|up| is_disc(name(d.path)) && !dirs.contains(up)) {
            dirs.push(up);
        }
    }
    for d in dirs {
        let dir = lib.folder(d);
        let alone = !dir.songs.is_empty() && dir.songs.iter().all(|&s| lib.song(s).album == album);
        let pictures: Vec<_> = lib.pictures(d).collect();
        all.extend(choose(&pictures, alone, a.name).into_iter().map(|p| Origin::File(join(dir.path, p))));
    }
    all
}
/// Is it certain that there is no picture of this album? Not before all its songs were opened.
pub fn bare(lib: &Library, album: u32, files: &dyn Files) -> bool {
    let unread = |&s: &u32| lib.songs[s as usize].flags & UNREAD != 0;
    !lib.album(album).songs.iter().any(unread) && sources(lib, album, files).is_empty()
}
/// `CD1`, `Disc 2`, `disk_03`
fn is_disc(name: &str) -> bool {
    let name = fold(name);
    let number = ["cd", "disc", "disk"].iter().find_map(|d| name.strip_prefix(d)).unwrap_or("").trim_start();
    !number.is_empty() && number.len() < 3 && number.bytes().all(|b| b.is_ascii_digit())
}
/// The pictures of a folder that show the album, the best first. If other albums are in the same folder (`alone` is false),
/// the name has to say that it is for the folder, or has to hold the name of this album as a word of its own.
fn choose<'a>(pictures: &[&'a str], alone: bool, album: &str) -> Vec<&'a str> {
    const WORDS: [&str; 7] = ["cover", "folder", "표지", "커버", "front", "album", "앨범"];
    const FOR_ALL: usize = 4;
    let whole = |s: &str| [" ", &fold(s), " "].concat();
    let named = |p: &str| whole(album).len() > 2 && whole(stem(p)).contains(&whole(album));
    let rank = |p: &str| {
        let (named, p) = (named(p), fold(stem(p)));
        let odd = ["small", "back"].iter().any(|w| p.contains(w));
        let exact = WORDS.iter().position(|w| p == *w).map(|i| (false, i));
        let word = exact.or_else(|| WORDS.iter().position(|w| p.contains(w)).map(|i| (true, i)));
        if alone {
            return word.or((pictures.len() == 1).then_some((true, 9))).map(|w| (odd, w));
        }
        if named {
            Some((odd, (false, 0)))
        } else {
            exact.filter(|w| w.1 < FOR_ALL).map(|w| (odd, w))
        }
    };
    let mut all: Vec<_> = pictures.iter().filter_map(|p| Some((rank(p)?, *p))).collect();
    all.sort_unstable();
    all.into_iter().take(2).map(|p| p.1).collect()
}

/// The number under which the picture of an album is kept: another one when there is another picture in its songs.
pub fn key(lib: &Library, album: u32) -> u64 {
    let a = lib.album(album);
    let from = a.songs.iter().copied().find(|&s| lib.song(s).cover.len > 0);
    // Change the namespace too: an old negative result must not hide a newly readable picture.
    let album_key = a.mark ^ 0x4643_5633_616c_6275;
    from.map_or(album_key, |s| album_key ^ inside_key(lib.mark(s), lib.song(s).cover))
}
/// File identity matters. Equal-length covers in the same folder often belong to different tracks.
pub fn inside_key(song: u64, place: Place) -> u64 {
    // A repaired Base64 field can have the same start and encoded length
    // as a previous miss. Use a separate cache key just for that wrapping.
    let revision = if matches!(place.kind, ft_media::Wrapping::OggBase64) { 8 } else { 0 };
    song.rotate_left(19)
        ^ place.at.rotate_left(35)
        ^ ((place.kind as u64 | revision) << 60)
        ^ (place.len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}
/// What `Covers` keeps of a picture that was read with `SIZE`
pub fn small(mut p: Picture) -> Res<(Vec<u8>, Colours)> {
    let two = colours(&p);
    print::crisp(&mut p)?;
    print::edge(&mut p);
    Ok((tile::rgb565(&p, SIZE)?, two))
}

/// Reads one picture, from the first of several places where there is one.
pub struct Look {
    /// Paths and places inside the files, the best one last
    from: Vec<(String, Option<Place>)>,
    /// The one that is being read
    now: Option<(String, Option<Place>)>,
    loader: Option<(u8, ft_photo::Job)>,
    fit: Fit,
    limit: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    /// More to do
    Working,
    Picture(Picture),
    /// None of the places has a picture that can be read.
    Nothing,
}
impl Look {
    /// A square of `size` points out of the middle of the picture; `limit` as for `Loader`.
    pub fn new(lib: &Library, from: Vec<Origin>, size: u16, limit: usize) -> Look {
        let place = |o| match o {
            Origin::Song(s) => (lib.song(s).path(), Some(lib.song(s).cover)),
            Origin::File(path) => (path, None),
        };
        let from = from.into_iter().rev().map(place).collect();
        Look { from, now: None, loader: None, fit: Fit { w: size, h: size, fill: true }, limit }
    }
    /// The same, but this place comes before all others.
    pub fn first(mut self, path: String, place: Option<Place>) -> Look {
        self.from.push((path, place));
        self
    }
    /// One step of the loader, or opening a file. An error means that the card or the memory failed and says nothing about
    /// the picture: ask again later, it begins with the same one.
    pub fn step(&mut self, files: &dyn Files) -> Res<Seen> {
        let next = match self.loader.take() {
            Some((turn, mut l)) => match l.step() {
                Ok(true) => l.finish().and_then(|a| match a {
                    ft_photo::Answer::Pixels(p) => p.turned(turn).map(Seen::Picture),
                    _ => Err(Error::Short),
                }),
                Ok(false) => {
                    self.loader = Some((turn, l));
                    Ok(Seen::Working)
                }
                Err(e) => Err(e),
            },
            None => {
                self.now = self.from.pop();
                let Some((path, place)) = &self.now else { return Ok(Seen::Nothing) };
                let file = files.open(path).and_then(|f| match place {
                    Some(p) => at_place(f, *p),
                    None => Ok(f),
                });
                file.and_then(|f| ft_photo::still(f, self.fit, self.limit)).map(|(turn, job)| {
                    self.loader = Some((turn, job.paper()));
                    Seen::Working
                })
            }
        };
        match next {
            Err(e @ (Error::Io(_) | Error::NoMemory)) => {
                self.from.extend(self.now.take());
                Err(e)
            }
            // damaged, too big or of a kind that nobody can read: the next one
            Err(_) => Ok(Seen::Working),
            seen => seen,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake;
    use ft_base::{crc32, Mem, Moody, Mortal};
    use std::sync::Arc;
    #[test]
    fn preflight_cover_upgrade_retries_wrapped_art_without_evicting_plain_art() {
        use ft_media::Wrapping;
        let previous = |p: Place| {
            91u64.rotate_left(19)
                ^ p.at.rotate_left(35)
                ^ (p.kind as u64) << 60
                ^ (p.len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        };
        for kind in [Wrapping::Plain, Wrapping::Unsync, Wrapping::OggBase64, Wrapping::Ogg, Wrapping::Member] {
            let p = Place { at: 105, len: 5321, kind };
            assert_eq!(inside_key(91, p) != previous(p), matches!(kind, Wrapping::OggBase64));
        }
    }

    #[test]
    fn the_right_picture_of_a_folder() {
        let scan = &["AlbumArtSmall.jpg", "AlbumArt_{0A-1B}_Large.jpg", "Folder.jpg", "back.png", "x.png"][..];
        for (pictures, alone, want) in [
            (scan, true, &["Folder.jpg", "AlbumArt_{0A-1B}_Large.jpg"][..]),
            (scan, false, &["Folder.jpg"]),
            (
                &["앨범.png", "Front.jpg", "\u{1111}\u{116d}\u{110c}\u{1175}.jpg", "COVER.JPEG"],
                true,
                &["COVER.JPEG", "\u{1111}\u{116d}\u{110c}\u{1175}.jpg"],
            ),
            (&["앨범.png", "Front.jpg"], false, &[]),
            (&["scan 1.jpg"], true, &["scan 1.jpg"]),
            (&["scan 1.jpg"], false, &[]),
            (&["scan 1.jpg", "scan 2.jpg"], true, &[]),
            (&["Someone - Blue Hour.jpg", "cover.jpg", "Red.jpg"], false, &["Someone - Blue Hour.jpg", "cover.jpg"]),
            (&["my cover.jpg"], false, &[]),
            (&[], true, &[]),
        ] {
            assert_eq!(choose(pictures, alone, "blue hour"), want, "{pictures:?}");
        }
        assert_eq!(choose(&["a.jpg"], false, ""), [""; 0]);
        // the name of the album as a word, not as a part of one
        for (album, picture, yes) in [
            ("IU", "IU - Palette.jpg", true),
            ("IU", "medium.jpg", false),
            ("1", "IMG_2011.jpg", false),
            ("1", "1.jpg", true),
            ("봄", "봄날의 곰.png", false),
            ("Blue Hour", "Someone_-_Blue_Hour_(2011).jpg", true),
        ] {
            assert_eq!(choose(&[picture, "x.png"], false, album).len(), yes as usize, "{album} {picture}");
        }
        for (name, yes) in
            [("CD1", true), ("Disc 2", true), ("disk_03", true), ("CD", false), ("cd 100", false), ("Discovery", false)]
        {
            assert_eq!(is_disc(name), yes, "{name}");
        }
    }

    /// A PNG of one colour, not compressed
    fn png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
        let rows: Vec<u8> = (0..h).flat_map(|_| [0].into_iter().chain(rgb.repeat(w as usize))).collect();
        let mut z = vec![0x78, 1];
        for (i, part) in rows.chunks(60_000).enumerate() {
            let n = part.len() as u16;
            z.push(((i + 1) * 60_000 >= rows.len()) as u8);
            z.extend(n.to_le_bytes().into_iter().chain((!n).to_le_bytes()).chain(part.iter().copied()));
        }
        let (a, b) =
            rows.iter().fold((1, 0), |(a, b), &v| ((a + v as u32) % 65_521, (b + (a + v as u32) % 65_521) % 65_521));
        z.extend((b << 16 | a).to_be_bytes());
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let head = [&w.to_be_bytes()[..], &h.to_be_bytes(), &[8, 2, 0, 0, 0]].concat();
        for (kind, data) in [(b"IHDR", &head), (b"IDAT", &z), (b"IEND", &vec![])] {
            let chunk = [&kind[..], data].concat();
            out.extend((data.len() as u32).to_be_bytes());
            out.extend(&chunk);
            out.extend(crc32(0, &chunk).to_be_bytes());
        }
        out
    }
    fn look(files: &dyn Files, paths: &[&str], limit: usize) -> Res<Seen> {
        let from = paths.iter().map(|&p| Origin::File(p.into())).collect();
        end(files, Look::new(&Library::empty(), from, SIZE as u16, limit))
    }
    fn end(files: &dyn Files, mut l: Look) -> Res<Seen> {
        for _ in 0..10_000 {
            match l.step(files)? {
                Seen::Working => {}
                seen => return Ok(seen),
            }
        }
        panic!("no end")
    }

    #[test]
    fn the_first_picture_that_can_be_read() {
        let m = Mem::new();
        m.put("/red.png", png(300, 200, [255, 0, 0]));
        m.put("/no.jpg", "not a picture");
        m.put("/cut.png", &png(300, 200, [255, 0, 0])[..40]);
        let Ok(Seen::Picture(p)) = look(&m, &["/gone.png", "/no.jpg", "/cut.png", "/red.png"], 3 << 20) else {
            panic!()
        };
        assert_eq!((p.w, p.h, &p.rgb[..3]), (128, 128, &[255, 0, 0][..]));
        let (px, two) = small(p).unwrap();
        assert_eq!((px.len(), two[0]), (crate::covers::BYTES, [255, 0, 0]));
        // red all over, but for the edge
        assert_eq!(px.chunks(2).filter(|c| **c != 0xF800_u16.to_le_bytes()).count(), 4 * 127);
        assert_eq!(look(&m, &["/no.jpg", "/gone.png"], 3 << 20), Ok(Seen::Nothing));
        assert_eq!(look(&m, &["/red.png"], 2_000), Ok(Seen::Nothing));
        assert_eq!(look(&m, &[], 3 << 20), Ok(Seen::Nothing));
        // inside a song, and in one that was cut since the scan
        let red = png(20, 30, [255, 0, 0]);
        m.put("/a.mp3", [b"head", &red[..], b"music"].concat());
        for (at, len, there) in [(4, red.len() as u32, true), (4, 1 << 20, false), (0, 20, false), (0, 0, false)] {
            let mut l = Look::new(&Library::empty(), Vec::new(), SIZE as u16, 3 << 20);
            l.from.push(("/a.mp3".into(), Some(Place { at, len, ..Place::default() })));
            assert_eq!(matches!(end(&m, l), Ok(Seen::Picture(p)) if p.rgb[..3] == [255, 0, 0]), there, "{at} {len}");
        }
        // a card that does not answer for a while: the same picture again, not the next one
        for (bad, call) in [(1, "open"), (2, "open")] {
            m.put("/blue.png", png(300, 200, [0, 0, 255]));
            let calls = std::sync::atomic::AtomicU32::new(0);
            let fails = |c: &str, _: &str| c == call && calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < bad;
            let sick = Moody { card: &m, fails };
            let from = ["/red.png", "/blue.png"].map(|p| Origin::File(p.into()));
            let mut l = Look::new(&Library::empty(), from.into(), SIZE as u16, 3 << 20);
            for _ in 0..bad {
                assert_eq!(l.step(&sick), Err(Error::Io(-2)));
            }
            assert!(matches!(end(&sick, l), Ok(Seen::Picture(p)) if p.rgb[..3] == [255, 0, 0]));
        }
        // a card that does not answer says nothing about the picture
        assert_eq!(look(&Mortal::new(m, 0), &["/red.png"], 3 << 20), Err(Error::Io(-1)));
    }
    /// A photo of a sleeve, with the telephone held upright
    #[test]
    fn the_right_way_up() {
        let photo = include_bytes!("../../image/tests/data/photo0.jpg");
        let words = b"\xff\xe1\0\x48Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0";
        let mut held = photo[..2].to_vec();
        held.extend(words);
        held.resize(2 + 2 + 0x48, 0);
        held.extend(&photo[2..]);
        let m = Mem::new();
        m.put("/a.jpg", photo.to_vec());
        m.put("/b.jpg", held);
        let [Ok(Seen::Picture(a)), Ok(Seen::Picture(b))] = ["/a.jpg", "/b.jpg"].map(|p| look(&m, &[p], 3 << 20)) else {
            panic!()
        };
        assert!(a.rgb != b.rgb && a.turned(6).unwrap().rgb == b.rgb);
    }
    #[test]
    fn sources_of_an_album() {
        let tag = |album| fake::Tag { artist: "Someone", album, ..Default::default() };
        let card = fake::Card::new(&[
            ("/m/Blue/CD1/1.mp3", tag("Blue")),
            ("/m/Blue/CD1/2.mp3", tag("Blue")),
            ("/m/Blue/cd 2/1.mp3", tag("Blue")),
            ("/m/Red/1.mp3", tag("Red")),
            ("/m/all/1.mp3", tag("Green")),
            ("/m/all/2.mp3", tag("Grey")),
        ]);
        for p in [
            "Blue/cover.jpg",
            "Blue/x.jpg",
            "Blue/CD1/scan.png",
            "Red/a.jpg",
            "all/folder.jpg",
            "all/Grey.png",
            "cover.jpg",
        ] {
            card.mem.put(&format!("/m/{p}"), "x");
        }
        let lib = fake::scan(&card, &Arc::new(Library::empty()));
        for (name, want) in [
            ("Blue", &["/m/Blue/CD1/1.mp3", "/m/Blue/CD1/2.mp3", "/m/Blue/CD1/scan.png", "/m/Blue/cover.jpg"][..]),
            ("Red", &["/m/Red/1.mp3", "/m/Red/a.jpg"]),
            ("Green", &["/m/all/1.mp3", "/m/all/folder.jpg"]),
            ("Grey", &["/m/all/2.mp3", "/m/all/Grey.png", "/m/all/folder.jpg"]),
        ] {
            let album = (0..lib.albums() as u32).find(|&i| lib.album(i).name == name).unwrap();
            let all: Vec<_> = sources(&lib, album, &card)
                .into_iter()
                .map(|o| match o {
                    Origin::Song(s) => lib.song(s).path(),
                    Origin::File(p) => p,
                })
                .collect();
            assert_eq!(all, want, "{name}");
            assert_ne!(key(&lib, album), lib.album(album).mark);
        }
        assert!(sources(&lib, 99, &card).is_empty());
    }
    /// A folder of songs without tags does not get the face of the only one that has a picture.
    #[test]
    fn a_picture_among_loose_songs() {
        let tag = |cover: bool, album| fake::Tag { artist: "Someone", album, bare: !cover, ..Default::default() };
        for (tags, want) in [
            ([(true, ""), (false, ""), (false, "")], 0),
            ([(true, ""), (true, ""), (false, "")], 2),
            ([(true, "Piers"), (false, "Piers"), (false, "Piers")], 1),
        ] {
            let files = ["/m/loose/a.mp3", "/m/loose/b.mp3", "/m/loose/c.mp3"];
            let songs: Vec<_> = files.into_iter().zip(tags.map(|(c, a)| tag(c, a))).collect();
            let card = fake::Card::new(&songs);
            let lib = fake::scan(&card, &Arc::new(Library::empty()));
            assert_eq!((lib.albums(), sources(&lib, 0, &card).len()), (1, want), "{tags:?}");
        }
    }
}
