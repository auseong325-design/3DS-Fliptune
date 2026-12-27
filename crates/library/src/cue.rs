// SPDX-License-Identifier: MIT
//! A whole record in one file, with a cue sheet beside it that says where each song begins. The scan puts the songs in the
//! place of the file. Sheets that name one file for each song have nothing to add to what those files say.
//!
//! Also the files that hold several songs by themselves, as those of game machines do.
use crate::scan::{alive, fill, tidy, Scan, MAX_NAMES};
use crate::table::{push, put, Rec, Str, BROKEN, BY_ITSELF, NONE, PART, PIECE, UNREAD};
use crate::{mark, MAX_SONGS};
use alloc::{format, string::String, vec::Vec};
use ft_base::{files, Error, Files, Res};
use ft_media::{cue, Info};

/// Most sheets have one or two kilobytes.
const LONGEST: usize = 64 << 10;

/// A file as it was found: among the new ones, or one that is in the old library
#[derive(Clone, Copy)]
enum Found {
    New(usize),
    Old(u32),
}
impl Scan {
    /// A folder with sheets. When it has the same sheets and the same files as before, its songs stay as they are and the
    /// sheets need not be read. Otherwise all of it is made anew, for any file can be the one that a sheet means.
    pub(crate) fn keep_parts(&mut self, dir: u16, folder: u32) -> Res<()> {
        let old = self.old.clone();
        let first = self.here.0;
        let mut parts = Vec::new();
        let songs = old.folder(folder).songs;
        for songs in songs.chunk_by(|&a, &b| old.rec(a).is_part() && old.rec(b).is_part() && old.file(a) == old.file(b))
        {
            if old.rec(songs[0]).is_part() {
                push(&mut parts, (mark(old.file(songs[0])), songs))?;
            }
        }
        parts.sort_unstable_by_key(|p| p.0);
        let of = |r: &Rec, text: &str| {
            let name = mark(r.file.of(text));
            let songs = parts.binary_search_by_key(&name, |p| p.0).ok().map(|i| parts[i].1)?;
            songs.iter().all(|&id| old.rec(id).size == r.size && old.rec(id).flags & UNREAD == 0).then_some(songs)
        };
        // a sheet that was changed without becoming longer or shorter is only seen when the owner asks for a new look
        let mut same = !self.retry && old.dir(folder as u16).sheets == self.found.dirs[dir as usize].sheets;
        let (new, mut n) = (
            &self.found.songs[first..],
            self.found.dirs[dir as usize].songs as usize - (self.found.songs.len() - first),
        );
        for r in new {
            match of(r, &self.found.text).filter(|_| same) {
                Some(songs) => n += songs.len(),
                None => same = false,
            }
        }
        if same && n == songs.len() {
            self.sheets.clear();
            for i in (first..self.found.songs.len()).rev() {
                let r = self.forget(i);
                of(&r, &self.found.text).unwrap_or(&[]).iter().for_each(|&id| self.keep(id, dir));
            }
            return Ok(());
        }
        // a sheet knows better than a file that says it has several songs, so that one becomes a new file again
        for &id in songs.iter().filter(|&&id| old.rec(id).by_itself()) {
            if self.found.place[id as usize] != dir {
                continue;
            }
            let first = old.beside_it(id)[0] == id;
            let Rec { size, file, .. } = *old.rec(id);
            self.found.place[id as usize] = NONE;
            self.uncount(dir, file.len as usize);
            // the songs of a disc have the sheet itself for a file, and that is read again anyway
            if first && files::ext(old.file(id)) != "cue" {
                let file = put(&mut self.found.text, old.file(id))?;
                push(&mut self.found.songs, Rec { size, file, folder: dir, flags: UNREAD, ..Rec::default() })?;
                self.count(dir, file.len as usize);
                self.progress.read += 1;
            }
        }
        Ok(())
    }

    /// In a folder without songs sheets describe images of discs. Those without music are known from the last time.
    pub(crate) fn empty_sheets(&mut self, dir: u16) -> Res<()> {
        if !self.images {
            self.sheets.clear();
        }
        let (old, folder) = (self.old.clone(), self.found.path(dir));
        let known = if self.retry { 0 } else { self.sheets.len() };
        for i in (0..known).rev() {
            let path = files::join(&folder, self.sheets[i].of(&self.found.text));
            if let Some((path, size)) = old.looked_at().find(|f| f.0 == path) {
                self.sheets.swap_remove(i);
                self.film(dir, files::name(path), size)?;
            }
        }
        Ok(())
    }
    /// Reads a cue sheet. One that cannot be read or makes no sense changes nothing.
    pub(crate) fn sheet(&mut self, files: &dyn Files, dir: u16, name: Str) -> Res<()> {
        let name = String::from(name.of(&self.found.text));
        let path = files::join(&self.found.path(dir), &name);
        let mut size = 0;
        let read = |b: Vec<u8>| {
            size = b.len() as u32;
            cue::parse(&b)
        };
        let sheet = match files.read(&path, LONGEST).and_then(read) {
            Ok(s) => s,
            Err(e @ (Error::Io(_) | Error::Missing)) if !alive(files) => return Err(e),
            Err(_) if size == 0 => return Ok(()),
            // it may be about nothing but data
            Err(_) => cue::Sheet::default(),
        };
        let mut sound = false;
        for tracks in sheet.tracks.chunk_by(|a, b| a.file == b.file) {
            let file = self.file(dir, &tracks[0].file, &name);
            sound |= file.is_some();
            let (n, in_order) = (tracks.len(), tracks.is_sorted_by(|a, b| a.number < b.number));
            if n < 2 || !in_order || self.progress.songs as usize + n > MAX_SONGS {
                continue;
            }
            if let Some(file) = file {
                self.cut(dir, file, &sheet, tracks)?;
            }
        }
        if !sound && self.images {
            self.contents(files, dir, &name, size)?;
        }
        Ok(())
    }
    /// The file that a sheet means. Many say `.wav` and lie beside a `.flac`, or the file was given the name of the sheet.
    fn file(&self, dir: u16, wanted: &str, sheet: &str) -> Option<Found> {
        let wanted = wanted.rsplit(['/', '\\']).next().unwrap_or(wanted);
        let (stem, sheet) = (files::stem(wanted), files::stem(sheet));
        let fits = |r: &Rec, text: &str| {
            let name = r.file.of(text);
            let is = |s: &str| files::stem(name).eq_ignore_ascii_case(s);
            match () {
                _ if r.is_part() => 0,
                _ if name.eq_ignore_ascii_case(wanted) => 3,
                _ if is(stem) => 2,
                _ => is(sheet) as u8,
            }
        };
        let (old, found) = (&self.old, &self.found);
        let (first, folder) = self.here;
        let new = found.songs.iter().enumerate().skip(first).map(|(i, r)| (fits(r, &found.text), Found::New(i)));
        let kept = old.folder(folder).songs.iter().filter(|&&id| found.place[id as usize] == dir);
        let kept = kept.map(|&id| (fits(old.rec(id), &old.text), Found::Old(id)));
        new.chain(kept).filter(|f| f.0 > 0).max_by_key(|f| f.0).map(|f| f.1)
    }
    /// Puts the songs in the place of the file.
    fn cut(&mut self, dir: u16, file: Found, sheet: &cue::Sheet, tracks: &[cue::Track]) -> Res<()> {
        let (old, found) = (&self.old, &mut self.found);
        let r = match file {
            Found::New(i) => &found.songs[i],
            Found::Old(id) => old.rec(id),
        };
        let (size, len) = (r.size, r.file.len as usize);
        if found.must + tracks.len() * len > MAX_NAMES {
            return Ok(());
        }
        let (file, mut at) = match file {
            Found::New(i) => (r.file, Some(i)),
            Found::Old(id) => {
                found.place[id as usize] = NONE;
                (put(&mut found.text, r.file.of(&old.text))?, None)
            }
        };
        self.uncount(dir, len);
        for t in tracks {
            let (part, flags) = ([t.start, t.end.unwrap_or(0)], UNREAD | PART);
            let mut r = Rec { size, file, folder: dir, flags, lyrics: part, track: t.number, ..Rec::default() };
            let mut title = tidy(&t.title);
            if title.is_empty() {
                title = format!("Track {}", t.number);
            }
            r.title = self.title(&title, file)?;
            r.artist = self.name(&t.performer)?;
            r.album_name = self.name(&sheet.title)?;
            r.album_artist = self.name(&sheet.performer)?;
            r.genre = self.genre(&sheet.genre)?;
            match at.take() {
                Some(i) => self.found.songs[i] = r,
                None => push(&mut self.found.songs, r)?,
            }
            self.count(dir, len);
            self.progress.read += 1;
        }
        Ok(())
    }
    /// Song `i` has been read, and it has a sheet or chapters of its own.
    pub(crate) fn chapters(&mut self, i: usize, info: &Info, sheet: &cue::Sheet) -> Res<()> {
        let r = self.found.songs[i];
        let end = info.ms as u64 * 3 / 40;
        let fits = sheet.tracks.last().is_some_and(|t| (t.start as u64) < end);
        if !fits || self.progress.songs as usize + sheet.tracks.len() > MAX_SONGS {
            return Ok(());
        }
        // a talk with named chapters is one of many of its series; a record is an album already
        let named = sheet.tracks.iter().any(|t| !t.title.is_empty());
        let (a, b) = if named { (&info.title, &info.album) } else { (&info.album, &info.title) };
        let title = [&sheet.title, a, b].into_iter().find(|s| !tidy(s).is_empty()).cloned();
        let title = title.unwrap_or_else(|| r.title.of(&self.found.text).into());
        let tracks = &sheet.tracks;
        let (performer, genre) = (sheet.performer.clone(), sheet.genre.clone());
        let sheet = cue::Sheet { title, performer, genre, ..Default::default() };
        self.cut(r.folder, Found::New(i), &sheet, tracks)?;
        self.read_parts(i, Some(info))?;
        for r in self.found.songs[i..].iter_mut().filter(|s| s.file == r.file) {
            r.kinds |= BY_ITSELF;
        }
        Ok(())
    }
    /// Song `i` has been read, and the file says that there are several: they take its place, as an album.
    pub(crate) fn pieces(&mut self, i: usize, info: &Info) -> Res<()> {
        let mut r = self.found.songs[i];
        let (mut n, len) = (info.pieces.len(), r.file.len as usize);
        // those behind the first one that are there already, with their names only
        let there = self.found.songs[i + 1..].iter().take_while(|s| s.file == r.file).count();
        let most = (MAX_SONGS + 1).saturating_sub(self.progress.songs as usize);
        let most = there + most.min(1 + MAX_NAMES.saturating_sub(self.found.must) / len.max(1));
        if n > most {
            if info.details.is_empty() {
                return Ok(());
            }
            // of a file that is no song itself as many as there is room for
            self.progress.over += (n - most) as u32;
            self.progress.full = true;
            n = most;
        }
        let whole = tidy(if info.title.is_empty() { &info.album } else { &info.title });
        let whole = if whole.is_empty() { r.title.of(&self.found.text).into() } else { whole };
        let album_name = if r.album_name == NONE { self.name(&whole)? } else { r.album_name };
        if !info.details.is_empty() && info.artist.is_empty() && !info.album.is_empty() {
            // `Game - Its second part.chd` names nobody
            r.artist = NONE;
        }
        let (nobody, whose, mut own_album) = (r.artist, r.album_artist, album_name);
        for (k, piece) in info.pieces.iter().enumerate().take(n) {
            let mut title = tidy(&piece.title);
            if let Some(own) = info.details.get(k) {
                if title.is_empty() {
                    title = format!("Track {}", if own.track > 0 { own.track } else { k as u16 + 1 });
                }
                fill(&mut r, own);
                r.artist = if own.artist.is_empty() { nobody } else { self.name_read(&own.artist, &own.said.artist)? };
                // songs of several albums may be packed into one file
                own_album =
                    if own.album.trim().is_empty() { album_name } else { self.name_read(&own.album, &own.said.album)? };
                r.album_artist = if own.album_artist.is_empty() {
                    whose
                } else {
                    self.name_read(&own.album_artist, &own.said.album_artist)?
                };
                r.genre = self.genre(if own.genre.is_empty() { &info.genre } else { &own.genre })?;
            }
            if title.is_empty() {
                title = format!("{whole} #{}", k + 1);
            }
            let known = self.found.songs[i + k.min(there)].title;
            let title = if title == known.of(&self.found.text) { known } else { self.title(&title, r.file)? };
            let flags = r.flags | PART | PIECE;
            let new =
                Rec { title, album_name: own_album, flags, lyrics: [0; 2], track: k as u16 + 1, ms: piece.ms, ..r };
            if k <= there {
                self.found.songs[i + k] = new;
            } else {
                push(&mut self.found.songs, new)?;
                self.count(r.folder, len);
            }
        }
        Ok(())
    }
    /// Keeps a title. Without room for it the name of the file has to do.
    fn title(&mut self, title: &str, file: Str) -> Res<Str> {
        if title.len() > self.spare {
            return Ok(file);
        }
        self.spare -= title.len();
        put(&mut self.found.text, title)
    }
    /// The file of part `i` has been opened, `None` if nothing can play it: that is all its parts need.
    pub(crate) fn read_parts(&mut self, i: usize, info: Option<&Info>) -> Res<()> {
        let file = self.found.songs[i].file;
        for j in i..self.found.songs.len() {
            if self.found.songs[j].file != file {
                continue;
            }
            let Some(info) = info else {
                self.found.songs[j].flags = BROKEN | PART;
                continue;
            };
            // what the sheet does not say
            let Rec { artist, album_name, album_artist, lyrics: part, .. } = self.found.songs[j];
            let mut or = |name, s: &str| if name == NONE { self.name(s) } else { Ok(name) };
            let names =
                (or(artist, &info.artist)?, or(album_name, &info.album)?, or(album_artist, &info.album_artist)?);
            if self.found.songs[j].genre[0] == NONE {
                self.found.songs[j].genre = self.genre(&info.genre)?;
            }
            let r = &mut self.found.songs[j];
            (r.artist, r.album_name, r.album_artist) = names;
            fill(r, info);
            (r.lyrics, r.ms) = (part, length(part, info.ms));
            // the second one: a sheet that belongs to a longer file
            r.flags |= if r.ms == 0 && info.ms > 0 { BROKEN | PART } else { PART };
        }
        Ok(())
    }
}
/// How long a song is, in a file of `whole` milliseconds (0: nobody knows).
fn length(part: [u32; 2], whole: u32) -> u32 {
    let ms = |at: u32| (at as u64 * 40 / 3).min(u32::MAX as u64) as u32;
    let end = match (ms(part[1]), whole) {
        (0, end) | (end, 0) => end,
        (end, whole) => end.min(whole),
    };
    end.saturating_sub(ms(part[0]))
}

#[cfg(test)]
mod tests {
    use crate::fake::{finish, reader, scan, Card, Tag};
    use crate::tests::{empty, load, same, store, verify};
    use crate::{Library, Lists, Scan};
    use ft_base::{Files, Mem, Rng};
    use std::sync::Arc;

    /// A sheet: album, and for each song its file, number, title and second of beginning
    fn sheet(album: &str, songs: &[(&str, u32, &str, u32)]) -> Vec<u8> {
        let mut s = format!("PERFORMER \"IU\"\r\nTITLE \"{album}\"\r\n");
        let mut file = "";
        for &(f, n, title, at) in songs {
            if f != file {
                s += &format!("FILE \"{f}\" WAVE\r\n");
                file = f;
            }
            s += &format!("  TRACK {n:02} AUDIO\r\n    TITLE \"{title}\"\r\n    INDEX 01 00:{at:02}:00\r\n");
        }
        s.into_bytes()
    }
    /// All songs in the order of the folders: file, title, part, milliseconds
    fn songs(lib: &Library) -> Vec<String> {
        let line = |i| {
            let s = lib.song(i);
            let part = s.part.map_or("whole".into(), |(a, b)| format!("{a}..{}", b.unwrap_or(0)));
            format!("{} {} {part} {}", s.file, s.title, s.ms)
        };
        (0..lib.len() as u32).map(line).collect()
    }
    /// A song that is 28 seconds long
    const RECORD: Tag = Tag { title: "Whole", artist: "Somebody", album: "File", ..EMPTY };
    const EMPTY: Tag = Tag {
        title: "",
        artist: "",
        album: "",
        by: "",
        track: 0,
        disc: 0,
        year: 0,
        compilation: false,
        bare: false,
        genre: "",
    };

    #[test]
    fn a_record_in_one_file() {
        let c = Card::new(&[("/m/a.flac", RECORD), ("/m/other.mp3", RECORD)]);
        let put = |name: &str, sheet: Vec<u8>| c.mem.put(&format!("/m/{name}"), sheet);
        let three = [("a.wav", 1, "One", 0), ("a.wav", 2, "", 10), ("a.wav", 3, "Three", 25)];
        put("a.cue", sheet("Record", &three));
        let lib = scan(&c, &empty());
        verify(&lib);
        let whole = "other.mp3 Whole whole 28000";
        let cut = ["a.flac One 0..750 10000", "a.flac Track 2 750..1875 15000", "a.flac Three 1875..0 3000", whole];
        assert_eq!((songs(&lib), c.opened()), (cut.map(String::from).to_vec(), 3));
        let s = lib.song(1);
        assert_eq!((s.artist, s.album, s.track, &s.address()[..]), ("IU", lib.song(0).album, 2, "/m/a.flac*2"));
        assert_eq!((lib.album(s.album).name, lib.album(s.album).artist), ("Record", "IU"));
        assert_eq!((lib.by_path("/m/A.flac*3"), lib.by_path("/m/a.flac")), (Some(2), Some(0)));

        // nothing new, nothing opened; also after a time in the index file
        assert!(Arc::ptr_eq(&scan(&c, &lib), &lib));
        let m = Mem::new();
        store(&m, &lib).unwrap();
        let back = Arc::new(load(&m).unwrap());
        assert!(same(&back, &lib) && Arc::ptr_eq(&scan(&c, &back), &back));
        assert_eq!(c.opened(), 0);
        // another song in the folder: the sheet could mean that one, so all of it is looked at once more
        c.mem.put("/m/new.mp3", RECORD.file());
        let lib = scan(&c, &lib);
        assert_eq!((lib.len(), c.opened()), (5, 3));
        c.mem.remove("/m/new.mp3").unwrap();

        // another sheet, none, a damaged one, one that is longer than the file
        put("a.cue", sheet("Record", &three[..2]));
        let lib = scan(&c, &lib);
        assert_eq!(songs(&lib), ["a.flac One 0..750 10000", "a.flac Track 2 750..0 18000", whole]);
        c.mem.remove("/m/a.cue").unwrap();
        let lib = scan(&c, &lib);
        assert_eq!(songs(&lib), ["a.flac Whole whole 28000", whole]);
        put("a.cue", b"FILE a.flac WAVE\nTRACK 01 AUDIO\nINDEX 01 soon".to_vec());
        let lib = scan(&c, &lib);
        assert_eq!(lib.len(), 2);
        c.opened();
        assert!(Arc::ptr_eq(&scan(&c, &lib), &lib) && c.opened() == 0);
        put("a.cue", sheet("Record", &[three[0], ("a.wav", 2, "Two", 50)]));
        let lib = scan(&c, &lib);
        assert_eq!((lib.song(0).broken, lib.song(1).broken, lib.song(1).ms), (false, true, 0));
        assert_eq!(c.opened(), 2);
    }
    #[test]
    fn files_with_several_songs() {
        let three = Tag { title: "One++Three", album: "", ..RECORD };
        let c = Card::new(&[("/m/a.flac", three), ("/m/b.mp3", RECORD)]);
        let lib = scan(&c, &empty());
        verify(&lib);
        let whole = "b.mp3 Whole whole 28000";
        assert_eq!(
            songs(&lib),
            ["a.flac One whole 1000", "a.flac One++Three #2 whole 2000", "a.flac Three whole 3000", whole]
        );
        let s = lib.song(2);
        assert_eq!((s.piece, s.track, s.source(), s.address()), (3, 3, "/m/a.flac*3".into(), "/m/a.flac*3".into()));
        let album = lib.album(s.album);
        assert_eq!((album.name, album.songs), ("One++Three", &[0, 1, 2][..]));
        // an old list names only the file
        assert_eq!(
            (lib.by_path("/m/a.flac"), lib.by_path("/m/a.flac*2"), lib.by_path("/m/a.flac*4")),
            (Some(0), Some(1), None)
        );
        c.opened();
        assert!(Arc::ptr_eq(&scan(&c, &lib), &lib));
        c.mem.put("/m/c.mp3", RECORD.file());
        let more = scan(&c, &lib);
        assert_eq!((more.len(), c.opened()), (5, 1));
        assert!(same(&more, &scan(&c, &empty())));
        // the file changes, then it is gone
        c.mem.put("/m/a.flac", Tag { title: "One+Two", ..three }.file());
        assert_eq!(scan(&c, &more).len(), 4);
        c.mem.remove("/m/a.flac").unwrap();
        assert_eq!(scan(&c, &more).len(), 2);
    }
    /// Lists, and what the DSi edition calls such songs
    #[test]
    fn found_from_outside() {
        let three = Tag { title: "One++Three", album: "", ..RECORD };
        let c = Card::new(&[("/m/a.flac", RECORD), ("/m/b.mp3", RECORD), ("/m/c.ogg", three)]);
        c.mem.put("/m/a.cue", sheet("Record", &[("a.wav", 1, "One", 0), ("a.wav", 2, "Two", 10)]));
        let lib = scan(&c, &empty());
        let text = "/m/a.flac\n/m/c.ogg*2\n#DSI-CUE:750,0\nsd:/m/a.flac\nD:\\x\\c.ogg\n/m/b.mp3*7\n/m/b.mp3*8\n\
                    #DSI-CUE:3,9\ngone.mp3\n";
        c.mem.put("/3ds/Fliptune/lists/l.m3u8", text);
        let read = || {
            let mut lists = Lists::default();
            while !lists.step(&c, &lib).unwrap() {}
            lists
        };
        let lists = read();
        assert_eq!((&lists.all[0].songs[..], lists.all[0].lost), (&[0, 1, 4, 1, 3, 4, 5, 2][..], 1));
        let mut list = lists.all[0].clone();
        let mut w = crate::lists::Writing::new(crate::lists::Put::new(&lib, &mut list, Some(&lists.all[0]))).unwrap();
        while !w.step(&c, &mut |f, copy, _| f.remove(copy).map(|_| true)).unwrap() {}
        let again = read();
        assert_eq!((&again.all[0].songs, again.all[0].lost), (&lists.all[0].songs, 1));
        let saved = String::from_utf8(c.mem.read("/3ds/Fliptune/lists/l.m3u8", 9999).unwrap()).unwrap();
        assert!(
            saved.contains("#DSI-CUE:0,750\n../../../m/a.flac\n") && saved.contains("#DSI-CUE:3,9\ngone.mp3\n"),
            "{saved}"
        );

        assert_eq!(
            (lib.songs_of("/m/a.flac"), lib.songs_of("/m/c.ogg*2"), lib.songs_of("/m/b.mp3*3")),
            (&[0, 1][..], &[4][..], &[2][..])
        );
        assert_eq!([3, 10, 99].map(|s| lib.at("/m/a.flac", s)), [Some((0, 3)), Some((1, 0)), Some((1, 89))]);
        assert_eq!(
            [lib.at("/m/c.ogg*3", 7), lib.at("/m/c.ogg", 7), lib.at("/m/b.mp3", 7), lib.at("/x", 7)],
            [Some((5, 7)), Some((3, 7)), Some((2, 7)), None]
        );
    }
    #[test]
    fn sheets_that_change_nothing() {
        let c = Card::new(&[("/m/1.mp3", RECORD), ("/m/2.mp3", RECORD)]);
        c.mem.put("/m/x.cue", sheet("Record", &[("1.mp3", 1, "One", 0), ("2.mp3", 2, "Two", 0)]));
        c.mem.put("/m/y.cue", sheet("Record", &[("1.mp3", 2, "One", 0), ("1.mp3", 1, "Two", 3)]));
        c.mem.put("/m/z.cue", sheet("Record", &[("gone.mp3", 1, "One", 0), ("gone.mp3", 2, "Two", 3)]));
        c.mem.put("/n/x.cue", vec![0xFF; 100_000]);
        let lib = scan(&c, &empty());
        assert_eq!((songs(&lib).len(), lib.song(0).part), (2, None));
        // the ones without music beside them are not even opened
        assert_eq!(c.opened(), 5);
    }
    /// `CD1/disc.nsf` and `CD2/disc.nsf` stand side by side in the library and are two files all the same.
    #[test]
    fn the_same_name_in_two_folders() {
        let file = Tag { title: "One+Two+", ..RECORD }.file();
        let c = Card::default();
        c.mem.put("/m/CD1/a.flac", file.clone());
        c.mem.put("/m/CD2/a.flac", file);
        let lib = scan(&c, &empty());
        c.opened();
        assert!(Arc::ptr_eq(&scan(&c, &lib), &lib));
        c.mem.put("/m/new.mp3", RECORD.file());
        let more = scan(&c, &lib);
        assert_eq!(c.opened(), 1);
        assert!(same(&more, &scan(&c, &empty())));
    }
    /// Two sheets that exchange their sizes, or names that exchange a letter, are seen as a change.
    #[test]
    fn sums_tell_exchanges() {
        let sum = |a: &str, b: &str| crate::mixed(crate::mark(a)).wrapping_add(crate::mixed(crate::mark(b)));
        for i in 0..2000 {
            assert_ne!(
                sum(&format!("/{i}a.cue405"), "/b.cue403") as u32,
                sum(&format!("/{i}a.cue403"), "/b.cue405") as u32
            );
            assert_ne!(sum(&format!("/{i}a1.jpg"), "/b2.jpg"), sum(&format!("/{i}a2.jpg"), "/b1.jpg"));
        }
    }
    /// Whatever happens to a card, looking for changes gives the same as reading everything anew.
    #[test]
    fn any_changes() {
        let mut r = Rng::new(12);
        let (mut cut, mut parts, mut early) = (0, 0, 0);
        for _ in 0..60 {
            let mut c = Card::default();
            let mut lib = empty();
            for _ in 0..12 {
                c.bad_folders.clear();
                for _ in 0..1 + r.below(4) {
                    let folder = ["/m", "/m/CD1", "/m/CD2", "/x"][r.below(4) as usize];
                    let name = format!("{folder}/{}", ["a.flac", "b.mp3", "a.cue", "b.cue"][r.below(4) as usize]);
                    if r.below(4) == 0 {
                        _ = c.mem.remove(&name);
                    } else if name.ends_with("cue") {
                        let files = [["a.wav", "a.wav", "b.wav"], ["a.flac", "b.mp3", "b.mp3"], ["b.mp3"; 3]];
                        let (which, album, n) = (r.below(3) as usize, r.below(2) as usize, r.below(2) as usize);
                        let files = files[which];
                        let list = [0, 1, 2].map(|i| (files[i], 1 + i as u32, ["", "One", "Two"][i], 7 * i as u32));
                        let mut sheet = sheet(["", "Record"][album], &list[..2 + n]);
                        // each one has another size: that is what tells a changed one
                        sheet.resize(400 + 4 * which + 2 * album + n, b'\n');
                        c.mem.put(&name, sheet);
                    } else {
                        let title = ["", "Whole", "Another whole", "One+Two++"][r.below(4) as usize];
                        let file = Tag { title, year: r.below(2) as u16 * 1990, ..RECORD }.file();
                        c.mem.put(&name, if r.below(9) == 0 { vec![7; r.below(9) as usize] } else { file });
                    }
                }
                let want = scan(&c, &empty());
                verify(&want);
                // sometimes it is cut off after the first part
                let mut s = Scan::with(lib.clone(), reader()).in_parts();
                // these cards are small: a part comes in the middle of the folders all the same
                s.next_part = 1 + r.below(3);
                let new = loop {
                    if let Some(lib) = s.step(&c).unwrap() {
                        verify(&lib);
                        early += !s.finished() as u32;
                        if s.finished() || r.below(3) == 0 {
                            break lib;
                        }
                    }
                };
                let new = finish(Scan::with(new, reader()), &c).unwrap();
                assert!(same(&new, &want), "{:#?}\n{:#?}", songs(&new), songs(&want));
                c.opened();
                assert!(Arc::ptr_eq(&scan(&c, &new), &new) && c.opened() == 0);
                c.bad_folders.push("/m".into());
                assert!(same(&scan(&c, &new), &new));
                // what changed while a folder could not be read is seen when it can be again
                c.mem.put(["/m/0.mp3", "/m/b.mp3"][r.below(2) as usize], RECORD.file());
                let half = scan(&c, &new);
                verify(&half);
                c.bad_folders.clear();
                let new = scan(&c, &half);
                assert!(same(&new, &scan(&c, &empty())));
                cut += (0..new.len() as u32).any(|i| new.song(i).part.is_some()) as u32;
                parts += new.len();
                lib = new;
            }
        }
        assert!(cut > 300 && parts > 2000 && early > 300, "{cut} {parts} {early}");
    }
}
