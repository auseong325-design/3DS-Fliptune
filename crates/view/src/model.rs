// SPDX-License-Identifier: MIT
//! Everything the screens may know and want. All answers come at once, out of memory.
use crate::words::{self, Words};
use alloc::{string::String, vec::Vec};
use ft_base::{Date, Error};
use ft_draw::Tex;
use ft_drawer::sticky::Slips;

/// A list with rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Shelf {
    #[default]
    Albums,
    Songs,
    Artists,
    Genres,
    /// Lists of songs: M3U8 files, stars, recently heard
    Lists,
    /// Inside one of them, by number
    Album(u32),
    Artist(u32),
    /// The one of the songs that say nothing about it has no name and is the last.
    Genre(u32),
    Folder(u32),
    List(u32),
    Stars,
    Recent,
    Queue,
    Found,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Song(u32),
    Album(u32),
    Artist(u32),
    Genre(u32),
    Folder(u32),
    List(u32),
    Stars,
    Recent,
}
/// A library identity which survives changes to the order of rows and folders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bookmark {
    Song(u64),
    Album(u64),
    Artist(u64),
    Genre(u64),
    Folder(u64),
    List(u64),
}
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    pub kind: Kind,
    pub name: &'a str,
    /// Second line or grey text: the artist of a song, of an album
    pub note: &'a str,
    /// Length of a song
    pub ms: u32,
    /// Songs inside
    pub count: u32,
    /// Number in front: track of an album; 0 for none
    pub number: u16,
    pub starred: bool,
    /// Pushed in as the next song
    pub pushed: bool,
    /// The song that plays (or its album, folder…)
    pub playing: bool,
    /// Heard already (queue)
    pub past: bool,
    /// The file is gone or cannot be played
    pub broken: bool,
}
impl<'a> Row<'a> {
    pub fn new(kind: Kind) -> Row<'a> {
        Row {
            kind,
            name: "",
            note: "",
            ms: 0,
            count: 0,
            number: 0,
            starred: false,
            pushed: false,
            playing: false,
            past: false,
            broken: false,
        }
    }
}
/// A shelf to jump to: its letter (`ㄱ`, `A`, `#`) and its first row
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    pub letter: &'static str,
    pub row: u32,
}
#[derive(Clone, Copy, Debug)]
pub struct Album<'a> {
    pub name: &'a str,
    pub artist: &'a str,
    pub year: u16,
    pub songs: u32,
    pub ms: u32,
    pub cover: Cover,
}
/// The small cover of an album, as far as it is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    /// 128x128 in this texture
    Here(Tex),
    /// It has one, on its way; its two colours if known
    Coming(Option<[[u8; 3]; 2]>),
    /// None anywhere: draw a sleeve with the name of the album, coloured by `seed`
    None { seed: u32 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Playing {
    /// Nothing chosen yet
    #[default]
    Nothing,
    Loading,
    Yes,
    Paused,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Now<'a> {
    pub state: Playing,
    pub id: u32,
    pub album: Option<u32>,
    pub title: &'a str,
    pub artist: &'a str,
    pub album_name: &'a str,
    pub ms: u32,
    pub len_ms: u32,
    pub starred: bool,
    pub ab: (Option<u32>, Option<u32>),
    /// `FLAC 24/96`, `MP3 320k`
    pub format: &'a str,
    /// Big cover in `Tex::COVER` is the one of this song
    pub cover: bool,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Status {
    pub date: Date,
    /// 0 to 5, and whether it is charging
    pub battery: u8,
    pub charging: bool,
    pub plug: bool,
    /// The volume slider of the console, 0 to 63: the only volume there is
    pub loud: u8,
    /// Songs looked at so far and songs found, while the card is being read
    pub scan: Option<(u32, u32)>,
    /// Minutes until the music stops by itself
    pub sleep: Option<u16>,
    /// It stops when this song is over
    pub after_song: bool,
    /// The search is still going
    pub searching: bool,
    /// Files with music that cannot be played, after the last look through the card
    pub left_out: u32,
    /// Six buttons: New 3DS and New 2DS XL
    pub new: bool,
    /// Which console it is: 0 3DS, 1 3DS XL, 2 New 3DS, 3 2DS, 4 New 3DS XL, 5 New 2DS XL. There is no other number.
    pub model: u8,
    /// Identified hardware with an 800-column upper LCD.
    pub wide: bool,
    /// The language of the console, what `Setting::Language` 0 stands for: its number in the settings, 0 as long as it is unknown
    pub language: i32,
}
/// Something to say in one line for a moment
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    /// Song by name
    Skipped(String, Error),
    GaveUp,
    /// The console may be too slow for this file, said before anything has happened
    Much,
    /// It is: the sound keeps breaking off
    Heavy,
    /// A song plays, but nothing is heard and it gets no further: the card or a part of the player does not answer
    Silent,
    PlugOut,
    /// Explain microphone use when headset remote detection is enabled.
    RemoteMic,
    RemoteUnavailable,
    /// It played through the speakers when the lid was closed
    Lid,
    CardFull,
    /// Nothing can be written: its little switch is on "lock"
    CardLocked,
    CardGone,
    /// New songs, songs gone
    Scanned(u32, u32),
    /// The card holds more songs than the player can: some are in no list
    TooMany,
    /// There is no memory for a queue as long as this one
    NoRoom,
    Encore,
    Saved,
    /// Something the owner wanted to change on the card stays as it was
    NotDone,
    /// A list takes no more songs than so many
    NotAll(u32),
    /// Stays as long as it rings (`Model::ringing`), whatever page is open. The model does not have to say it.
    Rings(Clock),
    /// The same for `Model::way`
    Way(u8, Option<u32>),
}

/// The Settings / Sound player. None selects a random A–D pressing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Credits {
    pub unlocked: bool,
    pub playing: Option<u8>,
    pub random: bool,
    pub opening: bool,
    pub paused: bool,
    pub finished: bool,
    /// Output position of the record. Seeking never changes the listening counter.
    pub ms: u32,
}

/// The room borrows the audio engine, and never sends transport keys to the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Record {
    Begin,
    Toggle,
    Seek(u32),
    Replay,
    Fade,
    Leave,
}

pub trait Model {
    fn credits(&self) -> Credits {
        Credits::default()
    }
    fn status(&self) -> Status;
    /// The number of the language of the screens
    fn language(&self) -> i32 {
        match self.setting(Setting::Language) {
            0 => self.status().language,
            n => n,
        }
    }
    /// The words of the screens, in the language of the settings
    fn words(&self) -> &'static Words {
        words::words(self.language())
    }
    /// The languages that can be chosen, by their numbers
    fn languages(&self) -> &[u8] {
        &[1, 2]
    }
    fn now(&self) -> Now<'_>;
    /// Stable identity and whether the user has assigned a photo, for the current song or album.
    fn jacket(&self, _album: bool) -> Option<(u64, bool)> {
        None
    }
    /// A song-level override or embedded picture differs from the album sleeve.
    fn track_jacket(&self, _id: u32) -> Option<Tex> {
        None
    }
    /// Unplugs and sleep deadlines since startup. A page may resume only across the same count.
    fn stops(&self) -> u32 {
        0
    }
    fn shuffle(&self) -> bool;
    /// 0 off, 1 all, 2 one
    fn repeat(&self) -> u8;
    /// Counts up whenever the contents of any shelf have changed.
    fn stamp(&self) -> u32;
    fn rows(&self, s: Shelf) -> u32;
    fn row(&self, s: Shelf, i: u32) -> Option<Row<'_>>;
    /// The name above the rows, its note, and the whole length in milliseconds
    fn title(&self, s: Shelf) -> (&str, &str, u32);
    fn heads(&self, s: Shelf) -> &[Head];
    fn album(&self, i: u32) -> Option<Album<'_>>;
    /// Stable references are optional. Old saves and simple models use name and position.
    fn bookmark(&self, _kind: Kind) -> Option<Bookmark> {
        None
    }
    fn locate(&self, _key: Bookmark) -> Option<Kind> {
        None
    }
    /// The album represented by a folder. Indexed libraries can include descendants.
    fn folder_album(&self, i: u32) -> Option<u32> {
        match self.row(Shelf::Folder(i), 0)?.kind {
            song @ Kind::Song(_) => self.find(Shelf::Albums, song),
            _ => None,
        }
    }
    /// Where the row lies that plays, or that shows this kind of thing
    fn find(&self, s: Shelf, k: Kind) -> Option<u32>;
    /// Restore a selection after a change. A playlist can contain the same song more than once.
    fn find_near(&self, s: Shelf, k: Kind, at: u32) -> Option<u32> {
        if matches!((s, k), (Shelf::List(_), Kind::Song(_))) {
            return (0..self.rows(s))
                .filter(|&i| self.row(s, i).is_some_and(|r| r.kind == k))
                .min_by_key(|i| i.abs_diff(at));
        }
        self.find(s, k)
    }
    /// Where a drop in the queue will actually land. None means the row is fixed.
    fn queue_target(&self, from: u32, to: u32) -> Option<u32> {
        let n = self.rows(Shelf::Queue);
        if from >= n {
            return None;
        }
        let to = to.min(n - 1);
        let Some(now) = self.find(Shelf::Queue, Kind::Song(self.now().id)) else { return Some(to) };
        if now == from {
            None
        } else {
            Some(to.max(now + (from > now) as u32))
        }
    }
    fn up(&self, s: Shelf) -> Option<Shelf>;
    /// What was typed in the search, as far as `Shelf::Found` belongs to it
    fn typed(&self) -> &str;
    /// How many songs, albums and artists were found, also more than `Shelf::Found` has rows
    fn found(&self) -> [u32; 3] {
        [self.rows(Shelf::Found), 0, 0]
    }
    fn setting(&self, s: Setting) -> i32;
    /// All words of the song that plays, `None` if it has none. The view finds the line that is sung now.
    fn lyrics(&self) -> Option<&[Line]>;
    fn graphics(&self) -> Option<&crate::cdg::Graphics> {
        None
    }
    /// Loudness left and right and in 24 regions, 0 to 1. All 0 when nothing plays.
    fn needle(&self) -> [f32; 2];
    fn bands(&self) -> [f32; 24];
    /// The newest wave, left and right, 128 for silence
    fn wave(&self) -> [[u8; WAVE]; 2] {
        [[128; WAVE]; 2]
    }
    /// The ten bands of a setting of the equalizer (`OWN`: the owner's), in half decibels, -24 to 24
    fn gains(&self, _eq: i32) -> [i8; BANDS] {
        [0; BANDS]
    }
    /// What the buttons do on the play page, see `screens::duty`; 0: as usual
    fn duties(&self) -> [u8; BUTTONS] {
        [0; BUTTONS]
    }
    /// Is this group of assets in memory?
    fn ready(&self, group: u16) -> bool;
    /// Why files were left out, and how many each (`WMA 3`, `읽을 수 없음 1`)
    fn left_out(&self) -> &[(String, u32)];
    /// Takes the next line to show.
    fn note(&self) -> Option<Note>;
    /// What is known about a song, for the page with its details
    fn info(&self, _song: u32) -> Info<'_> {
        Info::default()
    }

    // What the owner can change

    fn makes_lists(&self) -> bool {
        false
    }
    /// Changes only when the worker has written the requested queue to the card.
    fn saved_queue(&self) -> u32 {
        0
    }
    /// This list can be changed: every line of it was understood.
    fn changes(&self, _list: u32) -> bool {
        false
    }
    /// Songs in shelf order, keeping the previous selection and adding each song only once.
    fn select_all(&self, shelf: Shelf, picked: &mut Vec<u32>, limit: usize) {
        for i in 0..self.rows(shelf) {
            if picked.len() >= limit {
                break;
            }
            if let Some(Row { kind: Kind::Song(id), broken: false, .. }) = self.row(shelf, i) {
                if !picked.contains(&id) {
                    picked.push(id);
                }
            }
        }
    }
    fn list_limit(&self) -> usize {
        5_000
    }
    /// The name of the song's file without its ending, if the file can be moved: it is on the card, and no other song is in it
    fn movable(&self, _song: u32) -> Option<&str> {
        None
    }
    /// The file of this song can have this name: a card can bear it, it is another one, and nothing there has it.
    fn free(&self, _song: u32, _name: &str) -> bool {
        false
    }
    /// The shelves a song lies in: artist, album, folder
    fn homes(&self, _song: u32) -> [Option<Shelf>; 3] {
        [None; 3]
    }

    // For the pages of the drawer

    /// What a list on the card calls a song: its file, and for a part of one where it begins and ends, in 1/75 s (0: the end)
    fn file_of(&self, song: u32) -> (String, Option<(u32, u32)>) {
        let i = self.info(song);
        (ft_base::files::join(i.folder, i.file), None)
    }
    /// The song that a line of a list in this folder means. `from`: where it begins in its file, if the list says so
    fn song_of(&self, _line: &str, _folder: &str, _from: Option<u32>) -> Option<u32> {
        None
    }

    fn eye(&self) -> Seeing {
        Seeing::Off
    }
    /// What was taken last (`Intent::Shoot`). Hands it out once.
    fn shot(&self) -> Option<Shot> {
        None
    }
    /// Puts everything behind `out` that the microphone has heard since the last call: 16 bit, one channel, `EAR_RATE`.
    /// How many samples were lost before that, because nobody asked for two seconds
    fn ear(&self, _out: &mut Vec<i16>) -> u32 {
        0
    }
    /// The place in the sound that is being said, in its own milliseconds; `None`: silence
    fn said(&self) -> Option<u32> {
        None
    }
    /// The timer or the alarm, if it is set
    fn wake(&self, _which: Clock) -> Option<Wake> {
        None
    }
    /// The timer or the alarm that is heard at this moment. It is not set any more, and any button stops it.
    fn ringing(&self) -> Option<Clock> {
        None
    }
    /// The present song keeps the listener waiting: how much of the way is done in percent, and the place that computed music
    /// is on its way to. `None`: it is being unpacked.
    fn way(&self) -> Option<(u8, Option<u32>)> {
        None
    }
    /// Every file with a moving picture that the last look through the card has found: path and size
    fn films(&self) -> usize {
        0
    }
    fn film_file(&self, _i: usize) -> Option<(&str, u32)> {
        None
    }
    /// The film that is open
    fn film(&self) -> Option<&Screen> {
        None
    }
    /// The words inside it at this place, behind what is in `out`. True: they belong to the upper edge.
    fn film_line(&self, _ms: u32, _out: &mut String) -> Option<bool> {
        None
    }
    /// The points of that cover (`Now::cover`): 256 x 256, RGB565 in tiles
    fn picture(&self) -> Option<&[u8]> {
        None
    }
    /// What this page wrote down for itself with `Intent::Keep`, also in an earlier run
    fn kept(&self, _page: u8) -> &[u8] {
        &[]
    }
    /// The sticky notes on the song that plays, once they are read
    fn slips(&self) -> Option<&Slips> {
        None
    }
    /// What was kept in an earlier run has been read, or cannot be. Before that no page and no drawer begins: it would lie
    /// there as if it were new, and the first change would be written over what was kept.
    fn remembers(&self) -> bool {
        true
    }
}
/// What a page wants of a film (`Intent::Film`)
#[derive(Clone, Debug, PartialEq)]
pub enum Film {
    /// Opens the file. It stands still at this place until it is told to run. `sound`: which track. `force`: although it is
    /// too heavy for this console
    Open {
        path: String,
        from_ms: u32,
        sound: u8,
        words: u8,
        force: bool,
    },
    Run(bool),
    /// Exactly there
    Seek(u32),
    /// Somebody looks for a place: a picture near it, as soon as there is one, without sound
    Look(u32),
    Sound(u8),
    /// Which words of those inside the file, 0 for none
    Words(u8),
    /// Of a film with a stream for each eye only the left one is wanted.
    Flat(bool),
    Close,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reeling {
    #[default]
    Opening,
    Still,
    Runs,
    /// At its end
    Over,
    /// Too large or too heavy; `Screen::best` would do
    Heavy,
    Failed(Error),
}
/// Pictures for two eyes in one: beside each other or above each other. `Crossed`: the one for the right eye comes first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pair {
    #[default]
    None,
    Side,
    SideCrossed,
    Stack,
    StackCrossed,
}
/// The film that is open. It belongs to the one page that opened it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    pub state: Reeling,
    pub ms: u32,
    /// 0: not known
    pub len_ms: u32,
    /// `Tex::FILM` holds a picture of it.
    pub seen: bool,
    pub size: (u16, u16),
    /// Size of `Tex::FILM`; the film is its upper left corner.
    pub tex: (u16, u16),
    /// Shape of a point, width to height
    pub shape: (u32, u32),
    /// Pictures in a second, times 100
    pub fps: u32,
    /// How the file says that the pictures for two eyes lie in it
    pub pair: Pair,
    /// It has a picture of its own for the right eye, below the other one in the texture; whether that is there now
    pub other: Option<bool>,
    /// What would do for this console, for one that is too heavy: its size, and how else it differs (`MPEG-4`, `30 fps`)
    pub best: (u16, u16, &'static str),
    /// Too large even if pictures are skipped.
    pub too_large: bool,
    /// Languages (`ko`, `eng` or nothing) of the sound tracks and of the words inside
    pub sounds: Vec<String>,
    pub words: Vec<String>,
    pub sound: u8,
    /// It has sound, but nothing here can play it.
    pub mute: bool,
}
/// Samples of the microphone in a second
pub const EAR_RATE: u32 = 16_364;
/// How far the microphone is turned up, in half decibels. Somebody who speaks close to it does not overdrive it; a voice from an
/// arm's length is soft and made louder when it is played.
pub const EAR_GAIN: u8 = 60;
/// Which camera looks
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Eye {
    #[default]
    Off,
    /// One of the outer ones
    Outer,
    /// The outer ones together, for pictures with depth
    Both,
    /// The one above the upper screen
    Inner,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Seeing {
    #[default]
    Off,
    /// Takes about a second
    Opening,
    /// `Tex::EYE` (and `Tex::EYE_RIGHT`) hold a picture; counts up with every new one
    Yes(u32),
    /// The number the system gave as the reason
    Failed(i32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shoot {
    /// 400x240, 8 bit grey, from the pictures that are seen anyway: for reading codes
    Grey,
    /// 640x480. By both eyes if both are open, and then a little smaller: only what both have seen
    Picture,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Shot {
    Grey(Vec<u8>),
    /// RGB565, row by row
    Picture {
        w: u16,
        h: u16,
        left: Vec<u16>,
        right: Option<Vec<u16>>,
    },
    Failed(i32),
}
/// A sound that is not a song: a voice note, a bell. One channel.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Voice {
    pub rate: u32,
    pub samples: Vec<i16>,
}
impl AsRef<[i16]> for Voice {
    fn as_ref(&self) -> &[i16] {
        &self.samples
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Say {
    pub voice: alloc::sync::Arc<Voice>,
    pub from_ms: u32,
    /// 0.5 to 2; below 0 backwards, all of it from `from_ms: u32::MAX`
    pub speed: f32,
    /// The song waits meanwhile and goes on afterwards. Otherwise it goes on quietly.
    pub alone: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    Timer,
    Alarm,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wake {
    /// Timer: milliseconds that are left. Alarm: minutes since midnight
    pub at: u32,
    /// With the song that plays or comes next, instead of the bell
    pub song: bool,
    /// Alarm: again on these days of the week, bit 0 is Sunday; 0: once
    pub days: u8,
}
/// Empty or 0 where nothing is known
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Info<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
    pub year: u16,
    pub track: u16,
    pub ms: u32,
    /// Of the file, 0 if it is not known
    pub kbps: u16,
    pub format: &'a str,
    pub folder: &'a str,
    pub file: &'a str,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Line {
    /// `None`: words without times
    pub ms: Option<u32>,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Setting {
    /// Number of the theme
    Theme,
    /// 0 like the console, 1 Korean, 2 English
    Language,
    /// Letters in lists: 0 ordinary, 1 large
    Letters,
    /// Sounds of buttons: 0 off, 1 soft, 2 full, 3 full, but none over a song
    Clicks,
    /// Depth at the top of the slider, 0 to 4; 0 is flat
    Depth,
    /// Light follows the tilt of the console
    Tilt,
    /// Buttons for the left hand
    LeftHand,
    /// Screens off after so many seconds without a touch; 0 never
    Dim,
    /// L and R work with the lid closed
    LidKeys,
    /// Equal loudness: 0 off, 1 songs, 2 albums
    Level,
    /// Equalizer: number of the preset, last one: own
    Eq,
    /// Start playing by itself when the app starts
    AutoPlay,
    /// Picture and sound at the start: 0 none, 1 picture, 2 both
    Opening,
    /// 0 compatible, 1 wide
    Output,
    /// What the upper screen shows when nobody touches the console: 0 nothing, otherwise see `scene::saver::Kind`
    Saver,
    /// What the upper screen shows while a song plays: 0 the scene of the theme, 1 the cover, 2 the picture of the sound
    Upper,
    /// 0: nothing moves by itself, see `scene::Moment::plays`
    Motion,
    /// The song as another thing would play it: 0 as it is, radio, cassette, 8 bits, karaoke
    Guise,
    /// Bits of the toys whose leaflet has been seen
    Leaflets,
    /// Sticky notes of the song that plays: 0 they unfold by themselves, 1 only their corner, 2 nothing
    Notes,
    /// Photographs and reading on the upper screen: 0 for 400 columns, 1 for 800.
    Wide,
    /// Pause when the headphones come out, even with the lid open
    PauseOnUnplug,
    /// Enable detection of the wired headset's remote button
    HeadsetRemote,
}
/// Number of the equalizer setting that the owner has made
pub const OWN: i32 = 7;
/// Bands of the equalizer; points of the wave for each side
pub const BANDS: usize = 10;
pub const WAVE: usize = 96;
/// Buttons one can give another duty, and how many duties there are with `as usual`
pub const BUTTONS: usize = 20;
pub const DUTIES: u8 = 19;
impl Setting {
    pub const ALL: [Setting; 23] = {
        use Setting::*;
        [
            Theme,
            Language,
            Letters,
            Clicks,
            Depth,
            Tilt,
            LeftHand,
            Dim,
            LidKeys,
            Level,
            Eq,
            AutoPlay,
            Opening,
            Output,
            Saver,
            Upper,
            Motion,
            Guise,
            Leaflets,
            Notes,
            Wide,
            PauseOnUnplug,
            HeadsetRemote,
        ]
    };
}

/// What the owner wants.
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    /// This row of this list, the rest of the list follows
    Play(Shelf, u32),
    /// A song that cannot be played was chosen: say why.
    Why(u32),
    /// The whole list from its beginning, or mixed
    PlayAll(Shelf, bool),
    PlayPicked(Vec<u32>),
    Toggle,
    Next,
    Prev,
    Seek(u32),
    /// Forwards or backwards while a button is held
    SeekBy(i32),
    /// Software attenuation from the PC, -41 (mute) through 0 dB. The physical slider stays in charge.
    Attenuate(i8),
    /// In as the next song, or out again
    Push(u32, bool),
    /// Behind everything
    Append(Shelf, u32),
    Star(u32, bool),
    /// Rows of the queue
    Remove(u32),
    Move(u32, u32),
    ClearQueue,
    /// A new list of the owner with this name: the queue, or an empty one. If there is one with the name, this gets a number.
    NewList(String, bool),
    /// Name and selected song IDs in tap order. No playback or queue side effects.
    SavePicked(String, Vec<u32>),
    /// Album or song, frozen at picker entry. None restores automatic artwork.
    Jacket(bool, u64, Option<String>),
    /// Lists of the owner, by the number in `Kind::List`: one row out, one to another place, songs behind the others, a new
    /// name, and the whole list into the tin of the drawer
    ListRemove(u32, u32),
    ListMove(u32, u32, u32),
    ListAdd(u32, Vec<u32>),
    ListName(u32, String),
    ListThrow(u32),
    /// The file of this song goes into the tin; or it gets another name, without the ending
    Throw(u32),
    Rename(u32, String),
    /// A page of the drawer has put songs or lists back on the card: they are to be seen again
    Look,
    Shuffle(bool),
    Repeat(u8),
    Ab,
    Sleep(Option<u16>),
    SleepAfterSong,
    Search(String),
    Set(Setting, i32),
    /// The owner's own setting of the equalizer, see `Model::gains`
    Gains([i8; BANDS]),
    /// Button and duty, see `Model::duties`
    Duty(u8, u8),
    /// Look through the card again
    Rescan,
    Credit(Option<u8>),
    Record(Record),
    /// A sound, `0x100 * group + number` like the pictures: loudness, place from left (-1) to right (1), speed
    Sound(u16, f32, f32, f32),
    /// The sounds that were begun until now fade away
    Hush,
    /// Sensors a toy needs: tilt, turning, microphone
    Sensors(u8),
    /// Leave the app
    Quit,

    // From the pages of the drawer
    /// One side of a tape from this song on, in its order. It stops at its end.
    PlaySide(Vec<u32>, u32),
    /// The side that plays has been changed: these are its songs now. The present one goes on.
    Relist(Vec<u32>),
    /// Something that takes longer than a moment (see `work`)
    Work(crate::work::Work),
    /// The camera. Whoever opens it closes it.
    Eye(Eye),
    Shoot(Shoot),
    /// The microphone, to be heard with `Model::ear`
    Ear(bool),
    /// A sound beside the song; `None`: silence
    Say(Option<Say>),
    /// Continue the same forward speech at its end. One part ahead, same rate. `said` counts across parts.
    SayMore(alloc::sync::Arc<Voice>),
    /// Sets the timer or the alarm, or `None`. They ring without the page as long as the app runs.
    Wake(Clock, Option<Wake>),
    /// At most 1 KB that the page with this number wants to find again: its colours, where things lie, what was open
    Keep(u8, Vec<u8>),
    /// The music waits while a film is open, and goes on when it is closed.
    Film(Film),
}
pub type Intents = Vec<Intent>;
