// SPDX-License-Identifier: GPL-3.0-only
//! What the screens may ask, answered out of memory.
use crate::drawn::Drawn;
use crate::sleeves::Sleeves;
use crate::song;
use crate::state::{Last, Settings};
use crate::trade::Tiles;
use alloc::{collections::VecDeque, string::String, sync::Arc, vec, vec::Vec};
use core::cell::{Cell, OnceCell, RefCell};
use ft_base::files;
use ft_drawer::sticky::Slips;
use ft_dsp::{bands::REGIONS, chain};
use ft_library::find::{Counts, Hit};
use ft_library::{Library, Lists, Loud};
use ft_media::Gain;
use ft_play::{Id, Names, Origin, Player};
use ft_view::art;
use ft_view::model::{
    Album, Bookmark, Clock, Head, Info, Kind, Line, Note, Playing, Row, Seeing, Shot, Status, Wake, BANDS, BUTTONS,
    WAVE,
};
use ft_view::{Model, Now, Setting, Shelf};

/// The song of the last session as long as the library is not there. It has no other number then.
pub const LAST: Id = Id::MAX;

pub struct Shown {
    pub(crate) ear: RefCell<crate::senses::Ear>,
    pub(crate) sight: RefCell<crate::senses::Sight>,
    pub(crate) cinema: crate::cinema::Cinema,
    pub clocks: crate::clock::Clocks,
    /// The one that is heard at this moment
    pub ringing: Option<Clock>,
    pub way: Option<(u8, Option<u32>)>,
    /// The place in what is said beside the song
    pub said: Option<u32>,
    /// What pages and toys have kept, and whether the card was read
    pub kept: (bool, crate::kept::Notes),
    /// The rules, and with them the queue
    pub player: Player,
    pub settings: Settings,
    pub(crate) encore: crate::encore::Encore,
    pub lib: Arc<Library>,
    /// `lib` is the one of the card
    pub loaded: bool,
    pub last: Last,
    pub sleeves: Sleeves,
    /// Covers that somebody has drawn: they go before those of the files
    pub drawn: Arc<Drawn>,
    /// The sticky notes on the present song, read
    pub slips: Option<Slips>,
    pub heads: [Vec<Head>; 4],
    /// By song
    pub starred: Vec<bool>,
    pub loud: Vec<Loud>,
    /// In the order in which they were given
    pub stars: Vec<Id>,
    /// The newest first
    pub recent: Vec<Id>,
    pub lists: Lists,
    /// Available to queue restore/save only, until the sorted playlists arrive.
    pub resume_list: Option<(u64, Vec<Id>)>,
    /// They have been read once.
    pub listed: bool,
    /// Keys of the last queue save requested and the last one confirmed by the worker.
    pub queue_save: (u32, u32),
    /// Songs that are on their way into the tin
    pub leaving: Vec<Id>,
    /// All songs together
    pub ms: u32,
    pub left_out: Vec<(String, u32)>,
    /// Songs that could not be played since the start
    pub broken: Vec<Id>,

    pub typed: String,
    pub found: Vec<Hit>,
    pub counts: Counts,
    /// So many rows of them the screens have asked for
    pub seen: Cell<usize>,

    pub status: Status,
    pub playing: Playing,
    /// Length of the present song as the engine has found it, 0 as long as it has not
    pub len_ms: u32,
    /// `FLAC 24/96` of the present song, and of another one that was asked for in this frame
    pub format: String,
    pub other: OnceCell<(Id, String)>,
    /// The large cover on the picture chip is the one of the present song
    pub cover: Option<Tiles>,
    pub lifted: Option<Id>,
    pub words: Option<Vec<Line>>,
    pub graphics: Option<alloc::boxed::Box<ft_view::cdg::Graphics>>,
    /// Groups of assets that the renderer has, and their bytes
    pub groups: Vec<(u16, usize)>,
    /// The music of the opening is there as well
    pub music: bool,
    /// All fonts but the handwriting are there
    pub letters: bool,
    /// The languages that can be chosen
    pub tongues: Vec<u8>,
    pub needle: [f32; 2],
    pub bands: [f32; REGIONS],
    pub wave: [[u8; WAVE]; 2],
    /// Somebody has looked at the needle, at the bands, at the wave
    pub looked: [Cell<bool>; 3],
    pub notes: RefCell<VecDeque<Note>>,
    pub stamp: u32,
    /// Like `stamp`, but only for which songs are on the shelves, not for how they look
    songs: u32,
    /// The length of the shelf that was asked for last, and the `songs` it belongs to
    pub sum: Cell<(u32, Shelf, u32)>,
    /// There was no memory for the songs that were asked for
    pub refused: Cell<bool>,
}
impl Shown {
    /// Songs for the queue. None at all if there is no memory for them: then the queue stays as it is.
    fn gathered(&self, ids: impl Iterator<Item = Id> + Clone) -> Vec<Id> {
        let mut all = Vec::new();
        match all.try_reserve_exact(ids.clone().count()) {
            Ok(()) => all.extend(ids),
            Err(_) => self.refused.set(true),
        }
        all
    }
    fn copied(&self, ids: &[Id]) -> Vec<Id> {
        self.gathered(ids.iter().copied())
    }
    /// What there is to say about the library is known now: until then it is on its way, and not empty.
    pub fn arrived(&mut self) {
        self.status.scan = self.status.scan.filter(|&n| n != (0, 0));
    }
    pub fn new(player: Player, settings: Settings, last: Last, sleeves: Sleeves) -> Shown {
        Shown {
            encore: crate::encore::Encore::new(&settings),
            ear: Default::default(),
            sight: Default::default(),
            cinema: Default::default(),
            clocks: Default::default(),
            ringing: None,
            way: None,
            said: None,
            kept: Default::default(),
            player,
            settings,
            lib: Arc::new(Library::empty()),
            loaded: false,
            last,
            sleeves,
            drawn: Arc::default(),
            slips: None,
            heads: Default::default(),
            starred: Vec::new(),
            loud: Vec::new(),
            stars: Vec::new(),
            recent: Vec::new(),
            lists: Lists::default(),
            resume_list: None,
            listed: false,
            queue_save: (0, 0),
            leaving: Vec::new(),
            ms: 0,
            left_out: Vec::new(),
            broken: Vec::new(),
            typed: String::new(),
            found: Vec::new(),
            counts: Counts::default(),
            seen: Cell::new(0),
            // the library is on its way
            status: Status { scan: Some((0, 0)), ..Status::default() },
            playing: Playing::Nothing,
            len_ms: 0,
            format: String::new(),
            other: OnceCell::new(),
            cover: None,
            lifted: None,
            words: None,
            graphics: None,
            groups: Vec::new(),
            music: false,
            letters: false,
            tongues: vec![1, 2],
            needle: [0.0; 2],
            bands: [0.0; REGIONS],
            wave: [[128; WAVE]; 2],
            looked: Default::default(),
            notes: RefCell::default(),
            stamp: 1,
            songs: 1,
            sum: Cell::default(),
            refused: Cell::default(),
        }
    }
    pub fn song(&self) -> Option<Id> {
        self.player.queue.now()
    }
    pub fn say(&mut self, n: Note) {
        self.unsay(&n);
        let notes = self.notes.get_mut();
        // more than a few lines nobody reads
        notes.truncate(3);
        notes.push_back(n);
    }
    /// It is not so any more. On dark screens a line waits for as long as they are dark.
    pub fn unsay(&mut self, n: &Note) {
        self.notes.get_mut().retain(|x| x != n)
    }
    /// Other songs on some shelf
    pub fn changed(&mut self) {
        self.songs = self.songs.wrapping_add(1);
        self.repaint();
    }
    /// The same songs, but something about them is shown in another way
    pub fn repaint(&mut self) {
        self.stamp = self.stamp.wrapping_add(1);
    }
    /// Title, artist, album, length
    pub fn names(&self, id: Id) -> (&str, &str, &str, u32) {
        if id == LAST {
            let l = &self.last;
            return (&l.title, &l.artist, &l.album, l.len_ms);
        }
        let s = self.lib.song(id);
        (s.title, s.artist, self.lib.album(s.album).name, s.ms)
    }
    /// Songs of a shelf in the order of its rows. `None`: its rows are something else, or not in one piece.
    fn songs(&self, s: Shelf) -> Option<&[Id]> {
        Some(match s {
            Shelf::Songs => self.lib.songs(),
            Shelf::Album(i) => self.lib.album(i).songs,
            Shelf::Artist(i) => self.lib.artist(i).songs,
            Shelf::Genre(i) => self.lib.genre(i).songs,
            Shelf::List(i) => self.lists.all.get(i as usize).map_or(&[], |l| &l.songs),
            Shelf::Stars => &self.stars,
            Shelf::Recent => &self.recent,
            _ => return None,
        })
    }
    fn group(k: Kind) -> Option<Shelf> {
        Some(match k {
            Kind::Song(_) => return None,
            Kind::Album(i) => Shelf::Album(i),
            Kind::Artist(i) => Shelf::Artist(i),
            Kind::Genre(i) => Shelf::Genre(i),
            Kind::Folder(i) => Shelf::Folder(i),
            Kind::List(i) => Shelf::List(i),
            Kind::Stars => Shelf::Stars,
            Kind::Recent => Shelf::Recent,
        })
    }
    /// The songs on a shelf, the place of the chosen row, and the order to use when restoring them.
    pub fn play(&self, s: Shelf, row: u32) -> (Vec<Id>, usize, Origin) {
        // Starting a group from its parent is Play All inside that group.
        if let Some(group) = self.row(s, row).and_then(|r| Self::group(r.kind)) {
            let (songs, from) = self.all(group);
            return (songs, 0, from);
        }
        self.song_rows(s, row)
    }
    fn song_rows(&self, s: Shelf, row: u32) -> (Vec<Id>, usize, Origin) {
        let from = match s {
            Shelf::Album(i) => Origin::Album(self.lib.album(i).mark),
            Shelf::Artist(i) => Origin::Artist(self.lib.artist(i).mark),
            Shelf::Genre(i) => Origin::Genre(self.lib.genre(i).mark),
            Shelf::Folder(i) => Origin::FolderRows(self.lib.folder(i).mark),
            Shelf::List(i) => Origin::List(self.lists.all.get(i as usize).map_or(0, |l| l.mark)),
            Shelf::Stars => Origin::Favourites,
            Shelf::Recent => Origin::Recent,
            Shelf::Found => Origin::Search,
            _ => Origin::Songs,
        };
        let row = row as usize;
        match s {
            Shelf::Folder(i) => {
                let f = self.lib.folder(i);
                match row.checked_sub(f.folders.len()) {
                    Some(at) => (self.gathered(self.in_folder(i)), at, from),
                    None => (Vec::new(), 0, from),
                }
            }
            Shelf::Found => {
                let songs = |h: &Hit| if let Hit::Song(id) = *h { Some(id) } else { None };
                let before = self.found.iter().take(row).filter_map(songs).count();
                (self.gathered(self.found.iter().filter_map(songs)), before, from)
            }
            _ => (self.copied(self.songs(s).unwrap_or_default()), row, from),
        }
    }
    /// Everything on a shelf
    pub fn all(&self, s: Shelf) -> (Vec<Id>, Origin) {
        match s {
            Shelf::Folder(i) => (self.copied(self.lib.inside(i)), Origin::Folder(self.lib.folder(i).mark)),
            Shelf::Albums => (self.copied(self.lib.songs_by_album()), Origin::Albums),
            Shelf::Artists | Shelf::Genres | Shelf::Lists => (self.copied(self.lib.songs()), Origin::Songs),
            _ => {
                let (songs, _, from) = self.song_rows(s, 0);
                (songs, from)
            }
        }
    }
    /// All songs of something larger than a song
    pub fn inside(&self, k: Kind) -> Option<Vec<Id>> {
        Some(self.all(Self::group(k)?).0)
    }
    fn song_row(&self, id: Id) -> Row<'_> {
        let (name, note, _, ms) = self.names(id);
        Row {
            kind: Kind::Song(id),
            name,
            note,
            ms,
            count: 0,
            number: 0,
            starred: self.is_starred(id),
            pushed: self.player.queue.is_pushed(id),
            playing: self.song() == Some(id),
            past: false,
            broken: id != LAST && self.lib.is_broken(id) || self.broken.contains(&id) || self.leaving.contains(&id),
        }
    }
    pub fn is_starred(&self, id: Id) -> bool {
        self.starred.get(id as usize).copied().unwrap_or(false)
    }
    /// How much louder or softer a song is played: what its file says comes first, then what was measured, then a guess.
    pub fn gain(&self, id: Id) -> f32 {
        let level = self.settings.get(Setting::Level);
        if level == 0 {
            return 1.0;
        }
        let s = self.lib.song(id);
        let own = || song::gain(level, &if level == 2 { self.loud_album(id)? } else { self.loud_song(id)? });
        song::gain(level, &s.gain).or_else(own).unwrap_or(song::USUAL)
    }
    /// Is it worth the work to find out how loud it is?
    pub fn to_measure(&self, id: Id) -> bool {
        let level = self.settings.get(Setting::Level);
        level > 0 && song::gain(level, &self.lib.song(id).gain).is_none() && self.loud_song(id).is_none()
    }
    fn loud_song(&self, id: Id) -> Option<Gain> {
        self.loud.get(id as usize)?.gain()
    }
    /// `None` until all of its songs are known: within an album nothing may get louder or softer.
    fn loud_album(&self, id: Id) -> Option<Gain> {
        let a = self.lib.album(self.lib.song(id).album);
        if a.name.is_empty() {
            return self.loud_song(id);
        }
        let (mut sum, mut all, mut peak) = (0.0, 0.0, 0);
        for &i in a.songs.iter().filter(|&&i| !self.lib.song(i).broken && !self.broken.contains(&i)) {
            let (g, ms) = (self.loud_song(i)?, self.lib.song(i).ms as f32 + 1.0);
            sum += ms / chain::gain(g.track? as f32 / 50.0);
            all += ms;
            peak = peak.max(g.track_peak);
        }
        let db = -10.0 * libm::log10f(sum / all);
        Some(Gain { album: Some((db * 100.0) as i16), album_peak: peak, ..Gain::default() })
    }
    /// A row for something with songs inside
    fn group_row<'a>(&self, kind: Kind, name: &'a str, note: &'a str, songs: &[Id]) -> Row<'a> {
        let now = self.song().filter(|&id| id != LAST);
        let playing = now.is_some_and(|id| match kind {
            Kind::Album(i) => self.lib.song(id).album == i,
            Kind::Artist(i) => self.lib.song(id).performer == i,
            Kind::Genre(i) => self.lib.song(id).genres.contains(&i),
            // the songs of a folder have their numbers in one row
            Kind::Folder(_) => songs.first().is_some_and(|&first| (first..first + songs.len() as u32).contains(&id)),
            _ => songs.contains(&id),
        });
        Row {
            kind,
            name,
            note,
            ms: 0,
            count: songs.len() as u32,
            number: 0,
            starred: false,
            pushed: false,
            playing,
            past: false,
            broken: false,
        }
    }
    fn album_row(&self, i: u32) -> Row<'_> {
        let a = self.lib.album(i);
        self.group_row(Kind::Album(i), a.name, a.artist, a.songs)
    }
    fn artist_row(&self, i: u32) -> Row<'_> {
        let a = self.lib.artist(i);
        self.group_row(Kind::Artist(i), a.name, "", a.songs)
    }
    /// Milliseconds of music on a shelf, of the queue only what is still to come
    fn length(&self, s: Shelf) -> u32 {
        let (songs, shelf, ms) = self.sum.get();
        if (songs, shelf) == (self.songs, s) {
            return ms;
        }
        let sum = match s {
            Shelf::Queue => together(self.player.queue.ahead().map(|id| match id {
                LAST => Some(self.last.len_ms),
                _ => length(&self.lib, id),
            })),
            _ => together(self.songs(s).unwrap_or(&[]).iter().map(|&id| length(&self.lib, id))),
        };
        self.sum.set((self.songs, s, sum));
        sum
    }
}
/// For `together`
pub fn length(lib: &Library, id: Id) -> Option<u32> {
    (!lib.is_broken(id)).then(|| lib.ms(id))
}
/// How long all of them play. 0 if more than a tenth does not say its length, as in packed albums whose songs nobody has looked
/// into: then a sum would be far too short.
pub fn together(songs: impl Iterator<Item = Option<u32>>) -> u32 {
    let (mut sum, mut all, mut silent) = (0u32, 0, 0);
    for ms in songs.flatten() {
        (sum, all, silent) = (sum.saturating_add(ms), all + 1, silent + (ms == 0) as u32);
    }
    if silent * 10 > all {
        0
    } else {
        sum
    }
}
impl Model for Shown {
    fn track_jacket(&self, id: u32) -> Option<ft_draw::Tex> {
        (self.lifted == Some(id)).then_some(ft_draw::Tex::TRACK)
    }
    fn jacket(&self, album: bool) -> Option<(u64, bool)> {
        let n = self.now();
        let mark = if album {
            self.lib.album(n.album?).mark
        } else if n.id == LAST {
            self.last.mark
        } else if (n.id as usize) < self.lib.len() && n.state != Playing::Nothing {
            self.lib.mark(n.id)
        } else {
            return None;
        };
        Some((mark, self.drawn.choices.get(album, mark).is_some()))
    }
    fn credits(&self) -> ft_view::model::Credits {
        self.encore.menu
    }
    fn languages(&self) -> &[u8] {
        &self.tongues
    }
    fn films(&self) -> usize {
        self.lib.films().len()
    }
    fn film_file(&self, i: usize) -> Option<(&str, u32)> {
        self.lib.film(i)
    }
    fn film(&self) -> Option<&ft_view::model::Screen> {
        self.cinema.screen()
    }
    fn film_line(&self, ms: u32, out: &mut String) -> Option<bool> {
        self.cinema.line(ms, out)
    }
    fn ear(&self, out: &mut Vec<i16>) -> u32 {
        self.ear.borrow_mut().take(out)
    }
    fn eye(&self) -> Seeing {
        self.sight.borrow().seeing
    }
    fn shot(&self) -> Option<Shot> {
        self.sight.borrow_mut().shot()
    }
    fn said(&self) -> Option<u32> {
        self.said
    }
    fn wake(&self, which: Clock) -> Option<Wake> {
        self.clocks.get(which)
    }
    fn ringing(&self) -> Option<Clock> {
        self.ringing
    }
    fn way(&self) -> Option<(u8, Option<u32>)> {
        self.way
    }
    fn picture(&self) -> Option<&[u8]> {
        self.cover.as_ref().map(|t| &t[..])
    }
    fn file_of(&self, song: u32) -> (String, Option<(u32, u32)>) {
        if song == LAST {
            return (crate::song::file(&self.last.path).into(), None);
        }
        let s = self.lib.song(song);
        (s.source(), s.part.map(|(from, to)| (from, to.unwrap_or(0))))
    }
    fn song_of(&self, line: &str, folder: &str, from: Option<u32>) -> Option<u32> {
        self.lib.by_line(line, folder, from).filter(|id| !self.leaving.contains(id))
    }
    fn kept(&self, page: u8) -> &[u8] {
        self.kept.1.get(&page).map_or(&[], |k| k)
    }
    fn remembers(&self) -> bool {
        self.kept.0
    }
    fn status(&self) -> Status {
        self.status
    }
    fn stops(&self) -> u32 {
        self.player.stops()
    }
    fn now(&self) -> Now<'_> {
        let Some((id, ms)) = self.player.place() else { return Now::default() };
        let (title, artist, album_name, len_ms) = self.names(id);
        Now {
            state: self.playing,
            id,
            album: (id != LAST).then(|| self.lib.song(id).album).filter(|&i| (i as usize) < self.lib.albums()),
            title,
            artist,
            album_name,
            ms,
            len_ms: if self.len_ms > 0 { self.len_ms } else { len_ms },
            starred: self.is_starred(id),
            ab: self.player.ab(),
            format: &self.format,
            cover: self.cover.is_some(),
        }
    }
    fn shuffle(&self) -> bool {
        self.player.queue.shuffle()
    }
    fn repeat(&self) -> u8 {
        self.player.queue.repeat() as u8
    }
    fn stamp(&self) -> u32 {
        self.stamp
    }
    fn rows(&self, s: Shelf) -> u32 {
        match s {
            Shelf::Albums => self.lib.albums() as u32,
            Shelf::Artists => self.lib.artists() as u32,
            Shelf::Genres => self.lib.genres() as u32,
            Shelf::Lists => self.lists.all.len() as u32,
            Shelf::Folder(i) => {
                let f = self.lib.folder(i);
                let songs = if self.leaving.is_empty() { f.songs.len() } else { self.in_folder(i).count() };
                (f.folders.len() + songs) as u32
            }
            Shelf::Queue => self.player.queue.len() as u32,
            Shelf::Found => self.found.len() as u32,
            _ => self.songs(s).map_or(0, <[Id]>::len) as u32,
        }
    }
    fn row(&self, s: Shelf, i: u32) -> Option<Row<'_>> {
        let k = i as usize;
        if i >= self.rows(s) {
            return None;
        }
        Some(match s {
            Shelf::Albums => self.album_row(i),
            Shelf::Artists => self.artist_row(i),
            Shelf::Genres => {
                let g = self.lib.genre(i);
                self.group_row(Kind::Genre(i), g.name, "", g.songs)
            }
            Shelf::Lists => {
                let l = &self.lists.all[k];
                self.group_row(Kind::List(i), &l.name, "", &l.songs)
            }
            Shelf::Folder(i) => {
                let f = self.lib.folder(i);
                match f.folders.get(k) {
                    Some(&i) => {
                        let name = files::name(self.lib.folder(i).path);
                        self.group_row(Kind::Folder(i), name, "", self.lib.inside(i))
                    }
                    None if self.leaving.is_empty() => self.song_row(*f.songs.get(k - f.folders.len())?),
                    None => self.song_row(self.in_folder(i).nth(k - f.folders.len())?),
                }
            }
            Shelf::Queue => {
                let r = self.player.queue.row(k)?;
                Row { pushed: r.pushed, past: r.past, playing: r.now, ..self.song_row(r.id) }
            }
            Shelf::Found => {
                self.seen.set(self.seen.get().max(k + 1));
                match self.found[k] {
                    Hit::Song(id) => self.song_row(id),
                    Hit::Album(i) => self.album_row(i),
                    Hit::Artist(i) => self.artist_row(i),
                }
            }
            Shelf::Album(_) => {
                let id = self.songs(s)?[k];
                Row { number: self.lib.song(id).track, ..self.song_row(id) }
            }
            _ => self.song_row(self.songs(s)?[k]),
        })
    }
    fn title(&self, s: Shelf) -> (&str, &str, u32) {
        match s {
            Shelf::Album(i) => {
                let a = self.lib.album(i);
                (a.name, a.artist, self.length(s))
            }
            Shelf::Artist(i) => (self.lib.artist(i).name, "", self.length(s)),
            Shelf::Genre(i) => (self.lib.genre(i).name, "", self.length(s)),
            Shelf::List(i) => (self.lists.all.get(i as usize).map_or("", |l| &l.name), "", self.length(s)),
            Shelf::Folder(i) => (files::name(self.lib.folder(i).path), "", 0),
            Shelf::Songs => ("", "", self.ms),
            _ => ("", "", self.length(s)),
        }
    }
    fn heads(&self, s: Shelf) -> &[Head] {
        match s {
            Shelf::Songs => &self.heads[0],
            Shelf::Albums => &self.heads[1],
            Shelf::Artists => &self.heads[2],
            Shelf::Genres => &self.heads[3],
            _ => &[],
        }
    }
    fn album(&self, i: u32) -> Option<Album<'_>> {
        if i as usize >= self.lib.albums() {
            return None;
        }
        let a = self.lib.album(i);
        Some(Album {
            name: a.name,
            artist: a.artist,
            year: a.year,
            songs: a.songs.len() as u32,
            ms: a.ms,
            cover: self.sleeves.cover(i, a.mark),
        })
    }
    fn bookmark(&self, kind: Kind) -> Option<Bookmark> {
        let lib = &self.lib;
        Some(match kind {
            Kind::Song(i) if (i as usize) < lib.len() => Bookmark::Song(lib.mark(i)),
            Kind::Album(i) if (i as usize) < lib.albums() => Bookmark::Album(lib.album(i).mark),
            Kind::Artist(i) if (i as usize) < lib.artists() => Bookmark::Artist(lib.artist(i).mark),
            Kind::Genre(i) if (i as usize) < lib.genres() => Bookmark::Genre(lib.genre(i).mark),
            Kind::Folder(i) if (i as usize) < lib.folders() => Bookmark::Folder(lib.folder(i).mark),
            Kind::List(i) => Bookmark::List(self.lists.all.get(i as usize)?.mark),
            _ => return None,
        })
    }
    fn locate(&self, key: Bookmark) -> Option<Kind> {
        let lib = &self.lib;
        Some(match key {
            Bookmark::Song(k) => Kind::Song(lib.by_mark(k)?),
            Bookmark::Album(k) => Kind::Album(lib.album_by_mark(k)?),
            Bookmark::Artist(k) => Kind::Artist(lib.artist_by_mark(k)?),
            Bookmark::Genre(k) => Kind::Genre(lib.genre_by_mark(k)?),
            Bookmark::Folder(k) => Kind::Folder(lib.folder_by_mark(k)?),
            Bookmark::List(k) => Kind::List(self.lists.all.iter().position(|l| l.mark == k)? as u32),
        })
    }
    fn folder_album(&self, i: u32) -> Option<u32> {
        // The index already includes descendants. A folder may start with
        // another folder or have no songs of its own.
        let id = self.lib.inside(i).iter().copied().find(|id| !self.leaving.contains(id))?;
        self.find(Shelf::Albums, Kind::Song(id))
    }
    fn queue_target(&self, from: u32, to: u32) -> Option<u32> {
        self.player.queue.move_target(from as usize, to as usize).map(|i| i as u32)
    }
    fn find_near(&self, s: Shelf, k: Kind, at: u32) -> Option<u32> {
        if let (Shelf::List(_), Kind::Song(id)) = (s, k) {
            // Compare the numbers directly, without constructing or drawing each row.
            let songs = self.songs(s)?;
            if songs.get(at as usize) == Some(&id) {
                return Some(at);
            }
            return songs
                .iter()
                .enumerate()
                .filter(|(_, song)| **song == id)
                .map(|(i, _)| i as u32)
                .min_by_key(|i| i.abs_diff(at));
        }
        self.find(s, k)
    }
    fn find(&self, s: Shelf, k: Kind) -> Option<u32> {
        match (s, k) {
            (Shelf::Queue, Kind::Song(id)) if self.song() == Some(id) => {
                return self.player.queue.now_row().map(|r| r as u32)
            }
            (_, Kind::Song(LAST)) => return None,
            (Shelf::Songs, Kind::Song(id)) => return self.lib.row(id),
            (Shelf::Folder(i), Kind::Folder(child)) => {
                return self.lib.folder(i).folders.iter().position(|&id| id == child).map(|at| at as u32)
            }
            (Shelf::Folder(i), Kind::Song(id)) => {
                let folders = self.lib.folder(i).folders.len();
                return self.in_folder(i).position(|song| song == id).map(|at| (folders + at) as u32);
            }
            (Shelf::Albums, Kind::Song(id)) => return Some(self.lib.song(id).album).filter(|&a| a < self.rows(s)),
            (Shelf::Artists, Kind::Song(id)) => return Some(self.lib.song(id).performer).filter(|&a| a < self.rows(s)),
            (Shelf::Genres, Kind::Song(id)) => return Some(self.lib.song(id).genres[0]).filter(|&g| g < self.rows(s)),
            (Shelf::Albums, Kind::Album(i)) | (Shelf::Artists, Kind::Artist(i)) | (Shelf::Genres, Kind::Genre(i)) => {
                return (i < self.rows(s)).then_some(i)
            }
            _ => {}
        }
        match (self.songs(s), k) {
            (Some(songs), Kind::Song(id)) => songs.iter().position(|&s| s == id).map(|i| i as u32),
            (Some(_), _) => None,
            _ => {
                // looking is not showing
                let seen = self.seen.get();
                let row = (0..self.rows(s)).find(|&i| self.row(s, i).is_some_and(|r| r.kind == k));
                self.seen.set(seen);
                row
            }
        }
    }
    fn up(&self, s: Shelf) -> Option<Shelf> {
        match s {
            Shelf::Album(_) => Some(Shelf::Albums),
            Shelf::Artist(_) => Some(Shelf::Artists),
            Shelf::Genre(_) => Some(Shelf::Genres),
            Shelf::List(_) => Some(Shelf::Lists),
            Shelf::Folder(i) => self.lib.folder(i).parent.map(Shelf::Folder),
            _ => None,
        }
    }
    fn makes_lists(&self) -> bool {
        self.listed
    }
    fn saved_queue(&self) -> u32 {
        self.queue_save.1
    }
    fn changes(&self, list: u32) -> bool {
        self.lists.all.get(list as usize).is_some_and(|l| l.whole)
    }
    fn list_limit(&self) -> usize {
        ft_library::lists::LONGEST
    }
    fn select_all(&self, shelf: Shelf, picked: &mut Vec<Id>, limit: usize) {
        if picked.len() >= limit {
            return;
        }
        // No repeated folder walks or searches through thousands of already chosen songs.
        let bytes = self.lib.len().div_ceil(8);
        let mut seen = Vec::new();
        if seen.try_reserve_exact(bytes).is_err()
            || picked.try_reserve((limit - picked.len()).min(self.lib.len())).is_err()
        {
            self.refused.set(true);
            return;
        }
        seen.resize(bytes, 0u8);
        let mut mark = |id: Id| {
            let Some(byte) = seen.get_mut(id as usize / 8) else { return false };
            let bit = 1 << (id % 8);
            let new = *byte & bit == 0;
            *byte |= bit;
            new
        };
        for &id in picked.iter().chain(&self.leaving).chain(&self.broken) {
            mark(id);
        }
        let mut take = |songs: &mut dyn Iterator<Item = Id>| {
            for id in songs {
                if mark(id) && !self.lib.is_broken(id) {
                    picked.push(id);
                    if picked.len() == limit {
                        break;
                    }
                }
            }
        };
        match shelf {
            Shelf::Albums => {
                take(&mut (0..self.lib.albums() as u32).flat_map(|i| self.lib.album(i).songs.iter().copied()))
            }
            Shelf::Found => {
                take(&mut self.found.iter().filter_map(|h| if let Hit::Song(id) = *h { Some(id) } else { None }))
            }
            Shelf::Folder(i) => take(&mut self.lib.inside(i).iter().copied()),
            _ => take(&mut self.songs(shelf).unwrap_or_default().iter().copied()),
        }
    }
    fn movable(&self, song: u32) -> Option<&str> {
        self.whole_file(song).map(|s| files::stem(s.file))
    }
    fn free(&self, song: u32, name: &str) -> bool {
        self.can_be_called(song, name)
    }
    fn homes(&self, song: u32) -> [Option<Shelf>; 3] {
        crate::edits::homes(self, song)
    }
    fn typed(&self) -> &str {
        &self.typed
    }
    fn found(&self) -> [u32; 3] {
        [self.counts.songs, self.counts.albums, self.counts.artists]
    }
    fn setting(&self, s: Setting) -> i32 {
        self.settings.get(s)
    }
    fn slips(&self) -> Option<&Slips> {
        self.slips.as_ref()
    }
    fn graphics(&self) -> Option<&ft_view::cdg::Graphics> {
        self.graphics.as_deref()
    }
    fn lyrics(&self) -> Option<&[Line]> {
        self.words.as_deref()
    }
    fn needle(&self) -> [f32; 2] {
        self.looked[0].set(true);
        self.needle
    }
    fn bands(&self) -> [f32; REGIONS] {
        self.looked[1].set(true);
        self.bands
    }
    fn wave(&self) -> [[u8; WAVE]; 2] {
        self.looked[2].set(true);
        self.wave
    }
    fn duties(&self) -> [u8; BUTTONS] {
        self.settings.duties
    }
    fn gains(&self, eq: i32) -> [i8; BANDS] {
        match ft_dsp::eq::PRESETS.get(eq as usize) {
            Some(p) => p.1.map(|db| (2.0 * db) as i8),
            None => self.settings.gains,
        }
    }
    fn ready(&self, group: u16) -> bool {
        self.groups.iter().any(|g| g.0 == group)
            && match group {
                art::FACE => self.music,
                art::ENCORE => self.letters && (self.encore.sounds_ready || self.setting(Setting::Clicks) == 0),
                _ => self.letters,
            }
    }
    fn left_out(&self) -> &[(String, u32)] {
        &self.left_out
    }
    fn note(&self) -> Option<Note> {
        self.notes.borrow_mut().pop_front()
    }
    fn info(&self, song: u32) -> Info<'_> {
        let (title, artist, album, ms) = self.names(song);
        if song == LAST {
            let path = crate::song::file(&self.last.path);
            let (folder, file) = (files::folder(path), files::name(path));
            return Info { title, artist, album, ms, format: &self.format, folder, file, ..Info::default() };
        }
        let s = self.lib.song(song);
        let format = match self.other.get_or_init(|| (song, crate::song::format(&s))) {
            (id, format) if *id == song => format,
            _ => "",
        };
        Info {
            title,
            artist,
            album,
            year: s.year,
            track: s.track,
            ms,
            kbps: s.kbps,
            format,
            folder: s.dir,
            file: s.file,
        }
    }
}

/// Songs of the present library for `ft_play`
pub struct Real<'a>(pub &'a Shown);
impl Names for Real<'_> {
    fn mark(&self, id: Id) -> u64 {
        self.0.lib.mark(id)
    }
    fn id(&self, mark: u64) -> Option<Id> {
        self.0.lib.by_mark(mark)
    }
    fn list(&self, from: Origin) -> Option<Vec<Id>> {
        Some(self.0.copied(self.indexed(from)?))
    }
    fn rows(&self, from: Origin) -> Option<alloc::borrow::Cow<'_, [Id]>> {
        self.indexed(from).map(alloc::borrow::Cow::Borrowed)
    }
}
impl Real<'_> {
    fn indexed(&self, from: Origin) -> Option<&[Id]> {
        let (m, lib) = (self.0, &self.0.lib);
        let shelf = match from {
            Origin::Songs => Shelf::Songs,
            Origin::Albums => return Some(lib.songs_by_album()),
            Origin::Album(mark) => Shelf::Album(lib.album_by_mark(mark)?),
            Origin::Artist(mark) => Shelf::Artist(lib.artist_by_mark(mark)?),
            Origin::Genre(mark) => Shelf::Genre(lib.genre_by_mark(mark)?),
            Origin::Folder(mark) => return Some(lib.inside(lib.folder_by_mark(mark)?)),
            Origin::FolderRows(mark) => return Some(lib.folder(lib.folder_by_mark(mark)?).songs),
            Origin::List(mark) => {
                if let Some((_, songs)) = m.resume_list.as_ref().filter(|(id, _)| *id == mark) {
                    return Some(songs);
                }
                Shelf::List(m.lists.all.iter().position(|l| l.mark == mark)? as u32)
            }
            Origin::Favourites => Shelf::Stars,
            Origin::Recent | Origin::Search | Origin::Tape => return None,
        };
        m.songs(shelf)
    }
}
/// There is only the song of the last session.
pub struct Alone(pub u64);
impl Names for Alone {
    fn mark(&self, _: Id) -> u64 {
        self.0
    }
    fn id(&self, mark: u64) -> Option<Id> {
        (mark == self.0).then_some(LAST)
    }
    fn list(&self, _: Origin) -> Option<Vec<Id>> {
        Some(Vec::from([LAST]))
    }
}
