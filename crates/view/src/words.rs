// SPDX-License-Identifier: MIT
//! Every word on the screens, in Korean and English, side by side so that nothing is forgotten; the other languages are in
//! `lang/` and come from files. Names and values, no explanations and no advertising. A word may
//! be 1.6 times as long as the English one.
//!
//! `tools/words.py` collects the pairs. The comment above a word and `// tr:` beside it are all a translator knows of it.
use crate::model::{Clock, Note};
use alloc::{
    boxed::Box,
    format,
    string::{String, ToString},
    vec::Vec,
};
use core::{
    fmt::{Display, Write},
    sync::atomic::{AtomicPtr, Ordering},
};
use ft_base::{why, Date, Error};
pub use ft_text::words::Pair;
use ft_text::{
    tongue::{self, Tongue},
    words::{self, Table},
};

/// The words of one language, as fields and by their pair
pub struct Words {
    pub korean: bool,
    pub tongue: &'static Tongue,
    /// Nothing for the two languages of the source
    table: Option<&'static Table>,
    said: Said,
    /// The same words while a page of the drawer wants songs out of the lists
    giving: Option<&'static Words>,
}
impl core::ops::Deref for Words {
    type Target = Said;
    fn deref(&self) -> &Said {
        &self.said
    }
}
macro_rules! said {
    ($($(#[$note:meta])* $name:ident: $pair:tt,)*) => {
        /// Words that lists and themes ask for in every picture. Nothing but `&'static str`, so that all of them can be taken
        /// one after the other.
        #[repr(C)]
        #[derive(Clone, Copy)]
        pub struct Said { $($(#[$note])* pub $name: said!(type $pair),)* }
        const KO: Said = Said { $($name: said!(ko $pair),)* };
        const EN: Said = Said { $($name: said!(en $pair),)* };
        /// What tells two words apart whose Korean and English are the same, empty for all others
        const SENSE: Said = Said { $($name: said!(sense $pair),)* };
    };
    (type ($ko:literal, $en:literal $(, $sense:literal)?)) => { &'static str };
    (type [$($pair:tt),* $(,)?]) => { [&'static str; [$(said!(ko $pair)),*].len()] };
    (ko ($ko:literal, $en:literal $(, $sense:literal)?)) => { $ko };
    (en ($ko:literal, $en:literal $(, $sense:literal)?)) => { $en };
    (sense ($ko:literal, $en:literal $(, $sense:literal)?)) => { concat!($($sense)?) };
    ($way:ident [$($pair:tt),* $(,)?]) => { [$(said!($way $pair)),*] };
}
said! {
    // Tabs, always to be seen: one short word each
    /// Tab: the page with the song that is playing
    play: ("재생", "Play"),
    /// Tab: all music on the card
    shelf: ("목록", "Library"),
    /// Tab: the songs that play one after the other
    queue: ("대기열", "Queue"),
    /// Tab: a drawer full of toys and small tools
    drawer: ("서랍", "Drawer"),
    /// Tab
    settings: ("설정", "Settings"),
    /// Kinds of lists on narrow tabs of the library, also as titles of these lists
    kinds: [
        ("앨범", "Albums"),
        ("곡", "Songs"),
        ("가수", "Artists"),
        ("장르", "Genres"),
        ("폴더", "Folders"),
        ("재생목록", "Playlists"),
        ("즐겨찾기", "Favorites"),
        ("최근", "Recent"), // tr: songs played lately
    ],
    /// Row and title of the songs that do not say their genre
    no_genre: ("장르 없음", "No genre"),
    // Buttons above a list
    /// Small button: plays all songs of the list in their order. Also: everything
    all: ("모두", "All"),
    select: ("선택", "Select"),
    /// Small button: plays the songs of the list in mixed order
    mix: ("셔플", "Shuffle", "short"),
    /// Small button: empties the queue
    clear: ("비우기", "Clear"),
    /// The same button while it waits for the second touch
    sure: ("비울까요?", "Clear?"),
    /// Small button: makes a playlist of the queue; elsewhere: keeps what was made
    save: ("저장", "Save"),
    /// It has been saved
    saved: ("저장됨", "Saved"),
    /// Small button above a playlist: begins to change it
    edit: ("고치기", "Edit"),
    /// Small button: puts songs into the playlist or the page
    put: ("넣기", "Add"),
    /// Small button: ends the changing
    done: ("완료", "Done", "list"),
    new_list: ("새 목록", "New playlist"),
    /// Small button in the row of a song: it plays next, after the present one
    push: ("다음에", "Next"),
    /// The same button for a moment afterwards
    pushed: ("넣음", "Added", "next"),
    /// Mark at a song in the queue that was put in to play next
    next: ("다음", "Next"),
    /// Takes a row out of the queue or the playlist
    remove: ("빼기", "Remove"),
    /// Puts a song or playlist into the bin, from which it can come back
    throw: ("버리기", "Throw away"),
    /// The same button while it waits for the second touch
    throw_sure: ("버릴까요?", "Throw away?"),
    /// Row at the top of a folder: to the folder above it
    up: ("↑ 위로", "↑ Up"),
    // Small buttons of the play page and their values
    /// Playing again: button, setting and what a key can do
    repeat: ("반복", "Repeat"),
    /// Playing in random order: button and what a key can do
    shuffle: ("셔플", "Shuffle"),
    lyrics: ("가사", "Lyrics"),
    menu: ("메뉴", "Menu"),
    /// Value: not switched on
    off: ("끔", "Off"),
    /// Value: switched on
    on: ("켬", "On"),
    /// Values of Repeat
    repeats: [
        ("끔", "Off"),
        ("전체", "All"), // tr: all songs of the queue
        ("한 곡", "One"), // tr: only this song
    ],
    // Menu of the play page
    to_album: ("앨범으로 가기", "Go to album"),
    // tr: opens the page that gives every line of the lyrics its time
    timing: ("가사 맞추기", "Lyrics timing"),
    /// Plays the part between the points A and B again and again
    ab: ("구간 반복", "A-B repeat"),
    /// Stops the music after some time
    sleep: ("자동 멈춤", "Sleep timer"),
    /// Values of the sleep timer
    sleeps: [
        ("15분", "15 min"),
        ("30분", "30 min"),
        ("60분", "60 min"),
        ("90분", "90 min"),
    ],
    /// Minutes, behind a large number
    minute: ("분", "min"),
    /// Value of the sleep timer: stops when this song is over
    after_song: ("이 곡까지", "After this song"),
    info: ("곡 정보", "Song info"),
    // Names of rows in the details of a song
    /// Of a song
    title: ("제목", "Title"),
    artist: ("가수", "Artist"),
    album: ("앨범", "Album"),
    year: ("연도", "Year"),
    /// Number of the song on the album
    track: ("번호", "Track"),
    /// How long the song is
    length: ("길이", "Length"),
    /// Kind of the sound file: MP3, FLAC
    format: ("형식", "Format"),
    folder: ("폴더", "Folder"),
    /// Name of the file
    file: ("파일", "File"),
    // One line in the middle of an empty list
    no_music: ("등록된 음악 없음", "No music on the card"),
    no_stars: ("즐겨찾기 없음", "No favorites"),
    no_recent: ("들은 곡 없음", "Nothing played yet"),
    no_lists: ("재생목록 없음", "No playlists"),
    no_queue: ("빈 대기열", "Empty queue"),
    empty_list: ("빈 목록", "Empty playlist"),
    bare: ("빈 폴더", "Empty folder"),
    /// The search found nothing
    no_answer: ("없음", "No matches"),
    not_playing: ("재생 중인 곡 없음", "Not playing"),
    broken: ("재생할 수 없음", "Can't play this file"),
    /// The memory card is being read
    reading: ("읽는 중", "Loading"),
    // Keyboard
    hangul: ("한글", "한글"),
    latin: ("ABC", "ABC"),
    /// The space bar
    space: ("띄어쓰기", "Space"),
    /// Key of the keyboard: shows what was found
    show: ("보기", "Show"),
    // Settings
    /// The four pages of the settings, on tabs
    parts: [
        ("화면", "Screen"),
        ("소리", "Sound"),
        ("조작", "Controls"), // tr: buttons and touching
        ("카드", "Card"),     // tr: the memory card
    ],
    /// The look of the player
    theme: ("테마", "Theme"),
    language: ("언어", "Language"),
    /// Value of Language: the one the console is set to
    system: ("본체 언어", "Console language"),
    letters: ("글자", "Text size"),
    /// Values of Text size
    sizes: [("보통", "Normal"), ("크게", "Large")],
    /// How deep the 3D picture is
    depth: ("입체 깊이", "3D depth"),
    /// Shining things on the screen gleam when the console is tilted
    tilt: ("기울이면 빛나기", "Tilt to shine"),
    /// Moving pictures on the screen
    motion: ("움직임", "Movement"),
    /// After which time the screens go dark
    dim: ("화면 끄기", "Screen off"),
    dims: [
        ("끔", "Never"),
        ("30초", "30s"), // tr: seconds
        ("1분", "1m"),   // tr: minutes
        ("3분", "3m"),
    ],
    saver: ("화면 보호기", "Screen saver"),
    /// Names of the screen savers: `off`, then in the order of `scene::saver::Kind`
    savers: [
        ("끔", "Off"),
        ("시계", "Clock"),
        ("곡 정보", "Song"),
        ("아날로그", "Analog"), // tr: a clock with hands
        ("레코드", "Record"),   // tr: a vinyl record
        ("별밤", "Night sky"),
        ("카세트", "Cassette"),
        ("물방울 시계", "Water clock"), // tr: drops of water make the numbers
    ],
    /// X is the button X
    saver_hint: ("X  보호기 끄기", "X  Turn off saver"),
    /// For a moment after the button X
    saver_off: ("화면 보호기 끔", "Screen saver off"),
    /// What is seen and heard when the player starts
    opening: ("시작 그림", "Startup"),
    /// The sticky notes of the song that plays
    notes: ("붙임쪽지", "Sticky notes"),
    /// The note unfolds by itself, stays folded in the corner, or is not shown
    unfolds: [("펼침", "Open"), ("접음", "Folded"), ("끔", "Off")],
    /// A line of the menu of the song that plays: writes such a note
    note: ("쪽지 붙이기", "Add a note"),
    openings: [("끔", "Off"), ("그림", "Picture"), ("그림과 소리", "With sound")],
    /// The sounds of buttons
    clicks: ("버튼 소리", "Clicks"),
    /// Values of Clicks
    click: [
        ("끔", "Off"),
        ("정지 중", "Paused"), // tr: only while no music plays
        ("약하게", "Soft"),
        ("보통", "Normal"),
    ],
    eq: ("이퀄라이저", "Equalizer"),
    /// What the upper screen shows while a song plays
    upper: ("위 화면", "Upper screen"),
    /// Albums on a wheel to turn, instead of a list
    wheel: ("휠", "Wheel"),
    /// From the wheel to the ordinary list
    as_list: ("목록으로", "List view"),
    /// Values of Upper screen
    uppers: [
        ("장면", "Scene"), // tr: the picture of the theme
        ("표지", "Cover"), // tr: of the album
        ("파형", "Spectrum"),
    ],
    /// Values of Equalizer
    eqs: [
        ("끔", "Off"),
        ("저음", "Bass"),
        ("고음", "Treble"),
        ("목소리", "Vocal"),
        ("밤에 작게", "Late night"),
        ("이어폰", "Headphones"),
        ("스피커", "Speakers"),
        ("내 설정", "Custom"),
    ],
    /// Makes all songs equally loud
    level: ("음량 맞추기", "Volume leveling"),
    /// Values of Volume leveling
    levels: [
        ("끔", "Off"),
        ("곡", "Song"), // tr: every song alone
        ("앨범", "Album"),
    ],
    /// Makes the music sound like something else
    guise: ("음장", "Sound mode"),
    guises: [
        ("끔", "Off"),
        ("라디오", "Radio"),
        // tr: sounds like a cassette
        ("카세트", "Tape"),
        ("8비트", "8-bit"), // tr: like an old game
        ("노래방", "Karaoke"),
    ],
    /// The way the sound leaves the console
    output: ("소리 출력", "Output"),
    outputs: [("32 kHz", "32 kHz"), ("47 kHz", "47 kHz")],
    /// The hand that holds the pen
    hand: ("쓰는 손", "Main hand"),
    hands: [("오른손", "Right"), ("왼손", "Left")],
    /// Whether the buttons L and R work while the console is closed
    lid_keys: ("덮고 L·R", "L/R when closed"),
    /// Buttons of the console, in the order of `screens::duty`
    buttons: [
        ("A", "A"),
        ("X", "X"),
        ("Y", "Y"),
        ("SELECT", "SELECT"),
        ("←", "←"),
        ("→", "→"),
        ("↑", "↑"),
        ("↓", "↓"),
        ("L", "L"),
        ("L 길게", "Hold L"), // tr: the button L, pressed long
        ("R", "R"),
        ("R 길게", "Hold R"),
        ("ZL", "ZL"),
        ("ZL 길게", "Hold ZL"),
        ("ZR", "ZR"),
        ("ZR 길게", "Hold ZR"),
        ("C ←", "C ←"),
        ("C →", "C →"),
        ("C ↑", "C ↑"),
        ("C ↓", "C ↓"),
    ],
    /// What a button can do
    duties: [
        ("기본", "Default"), // tr: what the button does from the start
        ("없음", "None"),        // tr: the button does nothing
        ("재생·멈춤", "Play/pause"),
        ("이전 곡", "Previous"), // tr: to the song before
        ("다음 곡", "Next"),   // tr: to the next song
        ("5초 뒤로", "Back 5 s"),
        ("5초 앞으로", "Forward 5 s"),
        ("즐겨찾기", "Favorite"), // tr: marks the song with a star
        ("메뉴", "Menu"),
        ("찾기", "Search"),
        ("대기열", "Queue"),
        ("가사", "Lyrics"),
        ("반복", "Repeat"),
        ("셔플", "Shuffle"),
        ("구간 반복", "A-B repeat"),
        ("화면 끄기", "Screens off"),
    ],
    /// The music goes on by itself when the player starts
    auto_play: ("켜면 바로 재생", "Play on startup"),
    /// Pause when headphones are unplugged while the lid is open
    pause_on_unplug: ("이어폰 분리 시 멈춤", "Pause on unplug"),
    /// Button on the cable of a wired headset
    headset_remote: ("이어폰 리모컨", "Headset remote"),
    /// Heading over the folder with the music
    music: ("음악", "Music"),
    rescan: ("다시 읽기", "Rescan card"),
    /// The printed leaflets that lie with the toys of the drawer, with two or three hints
    leaflets: ("장난감 설명서", "Toy leaflets"),
    /// A button: each leaflet is shown once more
    once_more: ("다시 보기", "Show again"),
    /// Beside the number of songs that were found on the card
    on_card: ("등록된 곡", "Songs"),
    /// Beside the number of files that could not be read
    left_out: ("빠진 파일", "Skipped files"),
    version: ("버전", "Version"),
    /// Licences and thanks
    notices: ("저작권", "Credits"),
    // Days and dates
    /// Days of the week as short as the language has them, for narrow places
    days: [
        ("일", "Sun"),
        ("월", "Mon"),
        ("화", "Tue"),
        ("수", "Wed"),
        ("목", "Thu"),
        ("금", "Fri"),
        ("토", "Sat"),
    ],
    /// Days of the week in one letter, over the columns of a calendar
    days_letter: [
        ("일", "S"),
        ("월", "M"),
        ("화", "T"),
        ("수", "W"),
        ("목", "T"),
        ("금", "F"),
        ("토", "S"),
    ],
    /// Days of the week, standing alone
    days_long: [
        ("일요일", "Sunday"),
        ("월요일", "Monday"),
        ("화요일", "Tuesday"),
        ("수요일", "Wednesday"),
        ("목요일", "Thursday"),
        ("금요일", "Friday"),
        ("토요일", "Saturday"),
    ],
    /// Months, standing alone as a heading
    months: [
        ("1월", "January"),
        ("2월", "February"),
        ("3월", "March"),
        ("4월", "April"),
        ("5월", "May"),
        ("6월", "June"),
        ("7월", "July"),
        ("8월", "August"),
        ("9월", "September"),
        ("10월", "October"),
        ("11월", "November"),
        ("12월", "December"),
    ],
    /// Months, standing alone in a narrow place: at most 4 or 5 letters
    months_short: [
        ("1월", "Jan"),
        ("2월", "Feb"),
        ("3월", "Mar"),
        ("4월", "Apr"),
        ("5월", "May", "short"),
        ("6월", "Jun"),
        ("7월", "Jul"),
        ("8월", "Aug"),
        ("9월", "Sep"),
        ("10월", "Oct"),
        ("11월", "Nov"),
        ("12월", "Dec"),
    ],
    /// A day of a month, short; {0} is the day
    dates: [
        ("1월 {0}일", "Jan {0}"),
        ("2월 {0}일", "Feb {0}"),
        ("3월 {0}일", "Mar {0}"),
        ("4월 {0}일", "Apr {0}"),
        ("5월 {0}일", "May {0}"),
        ("6월 {0}일", "Jun {0}"),
        ("7월 {0}일", "Jul {0}"),
        ("8월 {0}일", "Aug {0}"),
        ("9월 {0}일", "Sep {0}"),
        ("10월 {0}일", "Oct {0}"),
        ("11월 {0}일", "Nov {0}"),
        ("12월 {0}일", "Dec {0}"),
    ],
    /// All that is left when the picture chip has stopped: two lines above, one below over the name of the file
    stopped: [
        ("화면을 그리는 칩이 멈췄어요", "The graphics chip has stopped"),
        ("전원을 껐다가 다시 켜 주세요", "Turn the console off and on again"),
        ("까닭은 SD 카드에 적어 두었어요", "Details are saved on the SD card"),
    ],
}
/// How many words are in `Said`
const MANY: usize = size_of::<Said>() / size_of::<&str>();
impl Said {
    fn all(&self) -> &[&'static str; MANY] {
        // SAFETY: `Said` is laid out like C and has nothing but `&'static str` and arrays of them: MANY words in a row.
        unsafe { &*core::ptr::from_ref(self).cast() }
    }
    fn all_mut(&mut self) -> &mut [&'static str; MANY] {
        // SAFETY: as above; every value of that type is a good one here.
        unsafe { &mut *core::ptr::from_mut(self).cast() }
    }
}
/// What went wrong, with the time; `ft_app::crash` writes it.
pub const LOG: &str = "3ds/Fliptune/trouble.log";
/// Formats that can be played, under `no_music`
pub const FORMATS: &str = "MP3 · AAC · FLAC · ALAC · Ogg · Opus · WAV";
/// In place of `push`, `pushed` and `all` while a page of the drawer wants songs: they are put in there, not into the queue.
const GIVE: [Pair; 3] = [
    Pair("넣기", "Add"),
    Pair("넣음", "Added"),        // tr: a song has been put into the page
    Pair("모두 넣기", "Add all"), // tr: small button: puts all songs of the list into the page
];
const fn source(korean: bool, giving: Option<&'static Words>) -> Words {
    let (tongue, mut said) = if korean { (tongue::KOREAN, KO) } else { (tongue::ENGLISH, EN) };
    if giving.is_none() {
        let [push, pushed, all] = GIVE;
        (said.push, said.pushed, said.all) = if korean { (push.0, pushed.0, all.0) } else { (push.1, pushed.1, all.1) };
    }
    Words { korean, tongue: &tongue::ALL[tongue], table: None, said, giving }
}
pub static KOREAN: Words = source(true, Some(&KOREAN_GIVING));
pub static ENGLISH: Words = source(false, Some(&ENGLISH_GIVING));
static KOREAN_GIVING: Words = source(true, None);
static ENGLISH_GIVING: Words = source(false, None);

impl Default for &'static Words {
    fn default() -> Self {
        &ENGLISH
    }
}
impl core::fmt::Debug for Words {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        f.write_str(self.tongue.code)
    }
}
/// The same language, and read just as far: there is each only once.
impl PartialEq for Words {
    fn eq(&self, other: &Words) -> bool {
        core::ptr::eq(self, other)
    }
}

/// The languages that have been read from their files. One stays when another is chosen: it costs its memory once, however often
/// somebody goes through the list.
static READ: [AtomicPtr<Words>; tongue::ALL.len()] =
    [const { AtomicPtr::new(core::ptr::null_mut()) }; tongue::ALL.len()];

/// Of a language by its number in the settings, which is its place in `tongue::ALL` and one. English until its file has been read.
pub fn words(language: i32) -> &'static Words {
    if language == 1 {
        return &KOREAN;
    }
    read(language).unwrap_or(&ENGLISH)
}
/// The words that came from a file
fn read(language: i32) -> Option<&'static Words> {
    let words = READ.get(usize::try_from(language).ok()?.checked_sub(1)?)?.load(Ordering::Acquire);
    // SAFETY: nothing but `keep` writes there, and what it writes lives as long as the program
    unsafe { words.as_ref() }
}
/// This language has to be read before it can be spoken.
pub fn is_missing(language: i32) -> bool {
    language > 2 && read(language).is_none()
}
/// From now on `words` finds this language.
pub fn keep(w: &'static Words) {
    if let Some(i) = tongue::by_code(w.tongue.code) {
        READ[i].store(core::ptr::from_ref(w).cast_mut(), Ordering::Release);
    }
}
/// The same words while a page of the drawer wants songs out of the lists
pub fn giving(w: &'static Words) -> &'static Words {
    w.giving.unwrap_or(w)
}
impl Words {
    /// A language of its own file, kept for as long as the program runs. What is missing in it stays English.
    pub fn load(tongue: &'static Tongue, file: &[u8]) -> Option<&'static Words> {
        let table: &'static Table = Box::leak(Box::new(Table::new(file)?));
        let mut said = EN;
        let pairs = KO.all().iter().zip(EN.all()).zip(SENSE.all());
        for (to, ((ko, en), sense)) in said.all_mut().iter_mut().zip(pairs) {
            *to = table.get(words::key_in(ko, en, sense)).unwrap_or(en);
        }
        let mut give = said;
        (give.push, give.pushed, give.all) = {
            let say = |p: Pair| table.get(words::key(p.0, p.1)).unwrap_or(p.1);
            (say(GIVE[0]), say(GIVE[1]), say(GIVE[2]))
        };
        let new = |said, giving| Words { korean: false, tongue, table: Some(table), said, giving };
        let giving: &'static Words = Box::leak(Box::new(new(give, None)));
        Some(Box::leak(Box::new(new(said, Some(giving)))))
    }
    /// The sign for something that goes on, in the direction in which it is read
    pub fn onward(&self) -> &'static str {
        ["›", "‹"][self.tongue.from_right() as usize]
    }
    /// A word of the pages, given in Korean and English
    pub fn tr(&self, ko: &'static str, en: &'static str) -> &'static str {
        match self.table {
            None if self.korean => ko,
            None => en,
            Some(t) => t.get(words::key(ko, en)).unwrap_or(en),
        }
    }
    /// Of the forms of a word, `{0} song|{0} songs`, the one for `n`. English forms are chosen as English counts, also where they
    /// stand for a word that its language does not have yet.
    fn counted(&self, ko: &'static str, en: &'static str, n: u32) -> &'static str {
        match self.table.map(|t| t.get(words::key(ko, en))) {
            Some(None) => words::form(en, ENGLISH.tongue, n),
            Some(Some(own)) => words::form(own, self.tongue, n),
            None => words::form(self.tr(ko, en), self.tongue, n),
        }
    }
    pub fn say(&self, Pair(ko, en): Pair) -> &'static str {
        self.tr(ko, en)
    }
    /// There are pictures with letters of this language in them.
    pub fn is_drawn(&self) -> bool {
        self.table.is_none()
    }
    /// Of a thing that there is only in Korean and in English, such as a picture with letters in it, a proper name or a legal
    /// line: the Korean one for Korean, the English one for all others
    pub fn either<T: Copy>(&self, [korean, english]: [T; 2]) -> T {
        if self.korean {
            korean
        } else {
            english
        }
    }
    /// A sentence with values in its places `{0}`, `{1}`, …
    pub fn trf(&self, ko: &'static str, en: &'static str, values: &[&dyn Display]) -> String {
        words::fill(self.tr(ko, en), values)
    }
    /// The same without memory of its own
    pub fn trf_short(&self, ko: &'static str, en: &'static str, values: &[&dyn Display]) -> Short {
        let mut t = Short::default();
        let _ = words::put(&mut t, self.tr(ko, en), values);
        t
    }
    /// A sentence with the number `n` in the place `{0}`. Of the forms, `{0} song|{0} songs`, it takes the one of the number.
    pub fn trn(&self, ko: &'static str, en: &'static str, n: u32) -> String {
        words::fill(self.counted(ko, en, n), &[&self.count(n)])
    }
    /// The same without memory of its own
    pub fn trn_short(&self, ko: &'static str, en: &'static str, n: u32) -> Short {
        let mut t = Short::default();
        let _ = words::put(&mut t, self.counted(ko, en, n), &[&self.count(n)]);
        t
    }
    /// `12,345`, as the language writes it
    pub fn count(&self, n: u32) -> Count {
        Count(n, self.tongue)
    }
    /// `1.5`, as the language writes it; `n` tenths
    pub fn tenths(&self, n: u32) -> Tenths {
        Tenths(n, self.tongue.tenths)
    }
    /// `12곡`, `1 song`
    pub fn songs(&self, n: u32) -> String {
        (*self.songs_short(n)).into()
    }
    /// The same for the rows of lists
    pub fn songs_short(&self, n: u32) -> Short {
        self.trn_short("{0}곡", "{0} song|{0} songs", n) // tr: {0}: how many
    }
    /// `48분`, `1시간 5분`, `1 h 5 min`
    pub fn long(&self, ms: u32) -> String {
        let min = (ms / 1000).div_ceil(60);
        let (h, m) = (min / 60, min % 60);
        match (h, m) {
            (0, _) => self.trf("{0}분", "{0} min", &[&m]), // tr: {0} minutes, as short as it can be
            (1..10, 1..) => self.trf("{0}시간 {1}분", "{0} h {1} min", &[&h, &m]), // tr: {0} hours, {1} minutes, short
            _ => self.trf("{0}시간", "{0} h", &[&h]),      // tr: {0} hours, as short as it can be
        }
    }
    /// `12곡 · 48분`
    pub fn about(&self, n: u32, ms: u32) -> String {
        match ms {
            0 => self.songs(n),
            _ => dotted(&[self.songs(n), self.long(ms)]),
        }
    }
    /// `12월 26일`, `Dec 26`
    pub fn day(&self, d: &Date) -> String {
        words::fill(self.dates[(d.month.clamp(1, 12) - 1) as usize], &[&d.day])
    }
    /// `12월 26일 토`, `Sat, Dec 26`
    pub fn day_of_week(&self, d: &Date) -> String {
        // tr: {0}: day of the week, short; {1}: a day of a month: Sat, Dec 26
        self.trf("{1} {0}", "{0}, {1}", &[&self.days[d.weekday() as usize % 7], &self.day(d)])
    }
    /// `2026년 12월`, `December 2026`
    pub fn month_of(&self, year: u16, month: u8) -> String {
        // tr: {0}: name of a month, {1}: the year
        self.trf("{1}년 {0}", "{0} {1}", &[&self.months[(month.clamp(1, 12) - 1) as usize], &year])
    }
    /// `30분`
    pub fn minutes(&self, m: u16) -> String {
        self.trf("{0}분", "{0} min", &[&m])
    }
    /// `읽는 중 312/1,204`
    pub fn reading(&self, scan: (u32, u32)) -> String {
        match so_far(scan, self) {
            n if n.is_empty() => self.reading.to_string(),
            n => self.trf("읽는 중 {0}", "Loading {0}", &[&n]), // tr: the memory card is being read; {0}: 312/1,204
        }
    }
    /// Songs that a page of the drawer has got so far
    pub fn given(&self, n: usize) -> String {
        self.trn("넣은 곡 {0}", "{0} added|{0} added", n as u32) // tr: {0}: how many songs were put into the page
    }
    /// `곡 24 · 앨범 3`, `24 songs · 3 albums`: songs, albums, artists as in `Model::found`; without what there is none of
    pub fn answers(&self, [songs, albums, artists]: [u32; 3]) -> String {
        // tr: what a search found; {0}: how many
        let songs = (songs > 0).then(|| self.trn("곡 {0}", "{0} song|{0} songs", songs));
        let albums = (albums > 0).then(|| self.trn("앨범 {0}", "{0} album|{0} albums", albums)); // tr: {0}: how many
        let artists = (artists > 0).then(|| self.trn("가수 {0}", "{0} artist|{0} artists", artists)); // tr: {0}: how many
        match [songs, albums, artists].into_iter().flatten().collect::<Vec<_>>() {
            none if none.is_empty() => self.songs(0),
            all => dotted(&all),
        }
    }
    /// One line for a moment
    pub fn note(&self, n: &Note) -> String {
        match *n {
            Note::Skipped(ref name, ref why) => format!("{} · {name}", self.why(why)),
            Note::GaveUp => self.tr("재생할 수 없는 곡이 이어져 멈춤", "Stopped: too many files won't play").into(),
            Note::Much => self.tr("이 3DS에는 무거운 파일이라 끊길 수 있음", "Heavy for this 3DS: it may skip").into(),
            Note::Heavy => {
                self.tr("이 3DS에는 무거운 파일이라 소리가 끊김", "Too much for this 3DS: the sound skips").into()
            }
            Note::Silent => self.tr("소리가 안 나옴 · 앱을 껐다 켜 주세요", "No sound: restart the app").into(),
            Note::PlugOut => self.tr("이어폰이 빠져서 멈춤", "Paused: headphones unplugged").into(),
            Note::RemoteMic => self.tr("버튼 감지에 마이크 사용 · 녹음 안 함", "Mic for buttons · No recording").into(),
            Note::RemoteUnavailable => self.tr("이어폰 리모컨을 쓸 수 없어요.", "Headset remote unavailable.").into(),
            Note::Lid => self.tr("이어폰 없이 덮어서 멈춤", "Paused: closed without headphones").into(),
            // tr: a song in a packed file, which has to be taken out before it is heard; {0}: how much of that is done
            Note::Way(part, None) => self.trf("압축 푸는 중 · {0}%", "Unpacking · {0}%", &[&part]),
            Note::Way(part, Some(to)) => {
                // tr: {0}: a time in the song, 1:20; {1}: how much of the way there is done
                self.trf("{0}까지 가는 중 · {1}%", "Going to {0} · {1}%", &[&&*time(to), &part])
            }
            Note::CardFull => self.tr("카드 가득 참", "Card full").into(),
            Note::CardLocked => self.tr("카드에 쓸 수 없음", "Can't write to the card").into(),
            Note::CardGone => self.tr("카드 없음", "No card").into(),
            Note::Scanned(0, 0) => format!("{} · {}", self.rescan, self.done),
            Note::Scanned(new, gone) => {
                // tr: found on the card since the last time; {0}: how many
                let new = (new > 0).then(|| self.trn("{0}곡 추가", "{0} song added|{0} songs added", new));
                // tr: no longer on the card; {0}: how many
                let gone = (gone > 0).then(|| self.trn("{0}곡 사라짐", "{0} song gone|{0} songs gone", gone));
                dotted(&new.into_iter().chain(gone).collect::<Vec<_>>())
            }
            Note::TooMany => self.tr("카드에 곡이 너무 많아 일부는 빠짐", "Too many songs: some are left out").into(),
            Note::Encore => self.tr("설정의 소리 탭에 특별 합주가 도착했어요", "New record in Settings / Sound").into(),
            Note::NoRoom => self.tr("메모리 부족", "Not enough memory").into(),
            Note::Saved => self.saved.into(),
            Note::NotDone => self.tr("바꾸지 못함", "Not changed").into(),
            // tr: not all of a list could be saved; {0}: how many
            Note::NotAll(n) => self.trn("{0}곡까지만 저장함", "Only {0} song saved|Only {0} songs saved", n),
            Note::Rings(Clock::Timer) => {
                self.tr("타이머 · 아무 버튼이나 누르면 멈춤", "Timer: any button stops it").into()
            }
            Note::Rings(Clock::Alarm) => {
                // tr: Y is a button of the console
                self.tr("알람 · Y는 5분 뒤에 다시, 다른 버튼은 멈춤", "Alarm: Y snoozes 5 min, others stop it").into()
            }
        }
    }
    /// Why a file was skipped, in two or three words
    pub fn why(&self, e: &Error) -> &'static str {
        match e {
            Error::Missing => self.tr("파일 없음", "File missing"),
            Error::Unsupported(why::LOCKED) => self.tr("암호가 걸린 파일", "Password-protected"),
            Error::Unsupported(why::PIECES) => self.tr("나뉜 압축 파일", "Split archive"), // tr: one of several parts
            Error::Unsupported(why::LARGE) => self.why(&Error::TooBig),
            Error::Unsupported(_) => self.tr("지원하지 않는 형식", "Format not supported"),
            Error::Bad(_) | Error::Short => self.tr("깨진 파일", "Damaged file"),
            Error::Io(_) => self.tr("카드를 읽을 수 없음", "Can't read the card"),
            Error::NoMemory | Error::TooBig => self.tr("너무 큰 파일", "File too big"),
            // tr: this console is too slow for it
            Error::TooHeavy => self.tr("이 3DS에는 너무 무거운 파일", "Too heavy for this 3DS"),
            Error::Full => self.tr("카드 가득 참", "Card full"),
            Error::Stopped => self.tr("멈춤", "Stopped"), // tr: the reading of a file was stopped
        }
    }
}
/// `12곡 · 48분`: things beside each other, not a sentence
pub fn dotted(parts: &[String]) -> String {
    parts.join(" · ")
}
/// How far the reading of the card has come: songs found while it goes through the folders, then `312/1,204`
pub fn so_far((read, found): (u32, u32), w: &Words) -> String {
    match read {
        0 if found == 0 => String::new(),
        0 => format!("{}", w.count(found)),
        _ => format!("{}/{}", w.count(read), w.count(found)),
    }
}
/// `12,345`: a number as a language groups it
pub struct Count(pub u32, pub &'static Tongue);
impl Display for Count {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        let Count(n, &Tongue { thousands: sign, grouped, .. }) = *self;
        match n {
            n if n < grouped => write!(f, "{n}"),
            n if n < 1_000_000 => write!(f, "{}{sign}{:03}", n / 1000, n % 1000),
            n => write!(f, "{}{sign}{:03}{sign}{:03}", n / 1_000_000, n / 1000 % 1000, n % 1000),
        }
    }
}
/// `1.5`: a number of tenths and what stands before the last
pub struct Tenths(pub u32, pub char);
impl Display for Tenths {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "{}{}{}", self.0 / 10, self.1, self.0 % 10)
    }
}
/// A few letters without memory of their own
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Short {
    // thirty letters of Georgian or Thai
    bytes: [u8; 95],
    n: u8,
}
impl Default for Short {
    fn default() -> Short {
        Short { bytes: [0; 95], n: 0 }
    }
}
impl core::ops::Deref for Short {
    type Target = str;
    fn deref(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.n as usize]).unwrap_or("")
    }
}
impl Write for Short {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let to = self.n as usize + s.len();
        self.bytes.get_mut(self.n as usize..to).ok_or(core::fmt::Error)?.copy_from_slice(s.as_bytes());
        self.n = to as u8;
        Ok(())
    }
}
/// `3:20`, `1:02:03`
pub fn time(ms: u32) -> Short {
    let (s, mut t) = (ms / 1000, Short::default());
    let _ = match s / 3600 {
        0 => write!(t, "{}:{:02}", s / 60, s % 60),
        h => write!(t, "{h}:{:02}:{:02}", s / 60 % 60, s % 60),
    };
    t
}
/// The same for a song in a list: nothing if only playing it will tell
pub fn length(ms: u32) -> Short {
    if ms > 0 {
        time(ms)
    } else {
        Short::default()
    }
}
/// `21:14`
pub fn clock(d: &ft_base::Date) -> Short {
    let mut t = Short::default();
    let _ = write!(t, "{}:{:02}", d.hour, d.min);
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_rescan_without_additions_or_removals_still_has_a_label() {
        let same = Note::Scanned(0, 0);
        assert_eq!(KOREAN.note(&same), "다시 읽기 · 완료");
        assert_eq!(ENGLISH.note(&same), "Rescan card · Done");
        assert_eq!(KOREAN.note(&Note::Scanned(2, 0)), "2곡 추가");
        assert_eq!(ENGLISH.note(&Note::Scanned(0, 1)), "1 song gone");
    }

    #[test]
    fn numbers_and_times() {
        assert_eq!((&*time(0), &*time(200_999), &*time(3_723_000)), ("0:00", "3:20", "1:02:03"));
        assert_eq!(&*time(u32::MAX), "1193:02:47");
        assert_eq!((&*length(0), &*length(200_999)), ("", "3:20"));
        assert_eq!(KOREAN.note(&Note::Way(41, Some(80_000))), "1:20까지 가는 중 · 41%");
        assert_eq!(KOREAN.about(12, 48 * 60_000), "12곡 · 48분");
        assert_eq!(ENGLISH.about(1, 61_000), "1 song · 2 min");
        assert_eq!(KOREAN.long(125 * 60_000), "2시간 5분");
        assert_eq!(ENGLISH.about(12_345, 0), "12,345 songs");
        assert_eq!(KOREAN.reading((0, 418)), "읽는 중 418");
        assert_eq!(KOREAN.reading((312, 1204)), "읽는 중 312/1,204");
        assert_eq!(KOREAN.answers([24, 3, 0]), "곡 24 · 앨범 3");
        let d = ft_base::Date { hour: 21, min: 4, ..Default::default() };
        assert_eq!(&*clock(&d), "21:04");
    }
    /// Polish and Spanish write 1234 without a sign and 12 345 with one, Dutch writes one in both.
    #[test]
    fn four_digits_stay_together_where_they_do() {
        let of = |code: &str, n| format!("{}", Count(n, &tongue::ALL[tongue::by_code(code).unwrap()]));
        assert_eq!(["pl", "es", "nl"].map(|c| of(c, 9_999)), ["9999", "9999", "9.999"]);
        assert_eq!(["pl", "es", "nl"].map(|c| of(c, 10_000)), ["10\u{202f}000", "10.000", "10.000"]);
        assert_eq!(["en", "es"].map(|c| of(c, 999)), ["999", "999"]);
    }
    /// The two words for May: whoever needs the short one has another line in `lang/`.
    #[test]
    fn one_pair_with_two_senses() {
        let file = words::file(&[(Pair("5월", "May"), "toukokuu")]);
        let w = Words::load(&tongue::ALL[tongue::by_code("fi").unwrap()], &file).unwrap();
        assert_eq!((w.months[4], w.months_short[4]), ("toukokuu", "May"));
        assert_eq!((KOREAN.months_short[4], ENGLISH.months_short[4]), ("5월", "May"));
    }
    /// A small Russian: some words, one of them with three forms, and nothing of the rest
    fn russian() -> &'static Words {
        let file = words::file(&[
            (Pair("재생 중인 곡 없음", "Nothing playing"), "Ничего не играет"),
            (Pair("{0}곡", "{0} song|{0} songs"), "{0} песня|{0} песни|{0} песен"),
            (Pair("맨 위로", "Top"), "Наверх"),
        ]);
        Words::load(&tongue::ALL[tongue::by_code("ru").unwrap()], &file).unwrap()
    }
    #[test]
    fn a_language_of_a_file() {
        let w = russian();
        assert_eq!(w.tr("맨 위로", "Top"), "Наверх");
        assert_eq!([1, 3, 12_345].map(|n| w.songs(n)), ["1 песня", "3 песни", "12\u{202f}345 песен"]);
        assert_eq!([w, &ENGLISH].map(|w| format!("{}", w.tenths(125))), ["12,5", "12.5"]);
        // what is missing counts as English does: 21 takes the form of 1 in Russian, and Japanese has only one form
        let missing = |w: &Words, n| w.trn("앨범 {0}", "{0} album|{0} albums", n);
        assert_eq!([1, 5, 21].map(|n| missing(w, n)), ["1 album", "5 albums", "21 albums"]);
        let ja = Words::load(&tongue::ALL[tongue::by_code("ja").unwrap()], &words::file(&[])).unwrap();
        assert_eq!([1, 5].map(|n| missing(ja, n)), ["1 album", "5 albums"]);
        assert_eq!([1, 5].map(|n| ja.trn_short("{0}곡", "{0} song|{0} songs", n).len()), [6, 7]);
        assert_eq!(
            (w.next, w.tr("없는 말", "No such word")),
            (ENGLISH.next, "No such word"),
            "what is missing stays English"
        );
        assert_eq!((w.either(["한", "en"]), w.is_drawn()), ("en", false));
        assert!(Words::load(w.tongue, b"FTW1").is_none());
        let n = tongue::by_code("ru").unwrap() as i32 + 1;
        // nobody else in these tests speaks Russian
        assert!(is_missing(n) && words(n) == &ENGLISH);
        keep(w);
        assert!(!is_missing(n) && words(n) == w);
        assert!(words(1) == &KOREAN && [0, 2, -1, 59, i32::MAX].iter().all(|&n| words(n) == &ENGLISH));
    }
}
