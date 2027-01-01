// SPDX-License-Identifier: MIT
//! A made-up card with music, for pictures and tests on the PC. Everything can be set from outside; `obey` does what an
//! intent asks for, so that the screens can be tried without a player. No real names in here.
//!
//! `Demo::new()` is the moment of the mock-ups: 여름 끝의 버스 at 1:12 of 3:20, out of the album 퇴근길 모음, number
//! `HOME` of the albums, which are sorted by name as on the console.
use crate::{
    art,
    model::{
        Album, Clock, Cover, Head, Info, Kind, Line, Model, Note, Now, Playing, Row, Seeing, Setting, Shelf, Shot,
        Status, Wake, BANDS, BUTTONS, OWN, WAVE,
    },
    Intent,
};
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};
use core::cell::RefCell;
use ft_base::{why, Date, Error, Rng};
use ft_draw::Tex;
use ft_drawer::sticky::Slips;
use ft_text::{hangul, order::Readings, Order};

/// The album of the mock-ups: 퇴근길 모음, 12 songs, its first one plays.
pub const HOME: u32 = 24;

/// How the cover of a made-up album is known: a picture of the group `DEMO`, on its way, none
#[derive(Clone, Copy, Debug, PartialEq)]
enum Art {
    Is(u16),
    Soon,
    No,
}
use Art::{Is, No, Soon};

/// Of the albums, one after the other; the last one says nothing.
const GENRES: [&str; 9] = ["가요", "록", "재즈", "영화 음악", "Electronic", "동요", "포크", "City Pop", ""];
const ALBUMS: &[(&str, &str, u16, Art)] = &[
    ("겨울 방학", "눈사람클럽", 2006, Is(10)),
    ("골목 사진관", "이층집", 2009, Is(14)),
    ("길 위에서", "오후네시", 2008, Is(12)),
    ("나무늘보의 하루", "느린우체국", 2012, No),
    ("다락방 라디오", "박하늘", 2005, Soon),
    ("두 번째 정거장에서 내리면 보이는 바다와 오래된 등대 이야기 (라이브 실황 완전판)", "남쪽바다", 2010, Is(15)),
    ("로켓과 고양이", "별사탕", 2007, Is(16)),
    ("문방구", "느린우체국", 2004, Soon),
    ("물고기자리", "하루", 2013, No),
    ("방", "이층집", 2009, Is(2)),
    ("별똥별 세는 밤", "작은곰", 2010, Is(17)),
    ("봄밤", "하루", 2012, Is(13)),
    ("비 오는 날의 정류장", "오후네시", 2010, Is(8)),
    ("산책", "느린우체국", 2011, Is(4)),
    ("셋", "트리오 셋", 2008, Is(6)),
    ("소풍", "별사탕", 2007, Is(9)),
    ("안개", "", 0, No),
    ("여름방학 숙제", "눈사람클럽", 2006, Is(11)),
    ("옥상", "박하늘", 2009, Soon),
    ("자전거", "남쪽바다", 2008, Is(18)),
    ("전파사", "이층집", 2003, No),
    ("창문 닦는 날", "하루", 2011, Soon),
    ("카세트 시절", "박하늘", 2002, No),
    ("토요일", "작은곰", 2012, Is(19)),
    ("퇴근길 모음", "오후네시", 2011, Is(0)),
    ("파도", "남쪽바다", 2012, Is(1)),
    ("편지", "느린우체국", 2006, Soon),
    ("하얀 고래", "작은곰", 2014, Is(20)),
    ("한낮의 그림자", "이층집", 2010, No),
    ("After the Fireworks", "Harbor Lane", 2005, Is(21)),
    ("Blue Bicycle", "Milo & the Kites", 2007, Soon),
    ("Coin Laundry Sessions", "Harbor Lane", 2008, Is(3)),
    (
        "Everything We Left in the Back Seat on the Long Way Home from the Coast (Deluxe Edition)",
        "The Saturday Mail Order Orchestra and Friends",
        2011,
        Is(22),
    ),
    ("Night Swim", "Ada Fern", 2006, Is(5)),
    ("Postcards", "Milo & the Kites", 2009, Soon),
    ("Satellite Kitchen", "Ada Fern", 2004, No),
    ("Turntable", "DJ Lemonade", 2008, Is(7)),
    ("Weekend Weather", "Harbor Lane", 2010, Is(23)),
    ("37도", "하루", 2015, No),
    ("1999", "DJ Lemonade", 1999, Soon),
];
/// Songs of the album in the mock-ups, 48 minutes together
const FIRST: [(&str, u32); 12] = [
    ("여름 끝의 버스", 200),
    ("유리창 자리", 245),
    ("두 정거장 전", 228),
    ("우산은 없지만", 271),
    ("불 켜진 약국", 177),
    ("골목 끝 집", 252),
    ("환승", 221),
    ("맨 뒷자리", 266),
    ("막차 시간", 238),
    ("강 건너 불빛", 284),
    ("계단에서 듣는 노래", 242),
    ("집 앞", 256),
];
const LONG: [&str; 4] = [
    "아무도 없는 운동장에서 혼자 부르던 노래를 이제는 네가 불러 주었으면 (어쿠스틱)",
    "Somewhere Between the Last Train and the First Light of Sunday Morning (Live at the Harbor)",
    "그날 우리가 놓친 버스는 어디로 갔을까",
    "The Year the Lighthouse Keeper Learned to Dance",
];
const HOW: [&str; 14] = [
    "오래된",
    "푸른",
    "마지막",
    "조용한",
    "작은",
    "느린",
    "비 오는",
    "달콤한",
    "잠든",
    "먼",
    "하얀",
    "늦은",
    "낯선",
    "반짝이는",
];
const WHAT: [&str; 22] = [
    "우산",
    "창가",
    "오후",
    "편지",
    "골목",
    "바다",
    "계절",
    "운동화",
    "전화",
    "노래",
    "나무",
    "저녁",
    "구름",
    "약속",
    "기차",
    "교실",
    "일기",
    "담장",
    "신호등",
    "빨래",
    "언덕",
    "새벽",
];
const HOW_EN: [&str; 12] =
    ["Paper", "Silver", "Slow", "Lost", "Quiet", "Seven", "Green", "Winter", "Second", "Borrowed", "Tiny", "Late"];
const WHAT_EN: [&str; 13] = [
    "Window",
    "Radio",
    "Summer",
    "Harbor",
    "Lantern",
    "Umbrella",
    "Avenue",
    "Orange",
    "Balcony",
    "Signal",
    "Garden",
    "Telephone",
    "Rain",
];
const WORDS: [(u32, &str); 14] = [
    (0, ""),
    (9_000, "창밖으로 여름이 지나가고"),
    (17_500, "우리는 맨 뒷자리에 앉아 있어"),
    (26_000, "졸다가 놓친 정거장마다"),
    (34_000, "누군가 손을 흔들어"),
    (43_500, ""),
    (52_000, "천천히 가도 괜찮아"),
    (60_500, "이 버스는 우리 집 앞을 지나니까"),
    (69_000, "해가 조금 짧아진 저녁에"),
    (78_000, "바람이 먼저 내리고"),
    (92_000, "이어폰을 나눠 낀 채로 아무 말 없이 창밖의 불빛을 하나씩 세어 보는 우리"),
    (118_000, "여름 끝의 버스"),
    (141_000, "다음 정거장은 가을"),
    (176_000, "여름 끝의 버스"),
];
const LISTS: [&str; 4] = ["비 오는 날", "운동할 때", "잠들기 전에 조용히 듣는 노래들", "Road Trip 2009"];
const FOLDERS: [(&str, Option<u32>); 5] =
    [("/", None), ("가요", Some(0)), ("Albums", Some(0)), ("녹음", Some(0)), ("2009 겨울", Some(1))];

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub name: String,
    pub artist: String,
    pub album: u32,
    pub track: u16,
    pub ms: u32,
    pub starred: bool,
    pub broken: bool,
    pub format: &'static str,
    /// Number of its folder; 0 is the card itself
    pub folder: u32,
    /// Its name in there
    pub file: String,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Queued {
    pub song: u32,
    pub pushed: bool,
}
/// A list of songs with a name
#[derive(Clone, Debug, Default, PartialEq)]
struct Group {
    name: String,
    songs: Vec<u32>,
}

pub struct Demo {
    /// Seconds of music, moves loudness and bands
    pub time: f64,
    pub state: Playing,
    /// Place in the song that plays
    pub ms: u32,
    /// `Now::cover`, the big one
    pub cover: bool,
    /// Its points, for things that take their colours from it
    pub picture: Option<Vec<u8>>,
    pub ab: (Option<u32>, Option<u32>),
    pub languages: Vec<u8>,
    pub shuffle: bool,
    pub repeat: u8,
    pub status: Status,
    pub credits: crate::model::Credits,
    pub settings: [i32; Setting::ALL.len()],
    /// The owner's own setting of the equalizer
    pub gains: [i8; BANDS],
    pub duties: [u8; BUTTONS],
    pub songs: Vec<Song>,
    pub queue: Vec<Queued>,
    /// It is the side of a tape and stops at its end.
    pub tape: bool,
    /// Row of the queue that plays
    pub at: usize,
    pub lines: Vec<Line>,
    pub lyrics: bool,
    /// Every group of assets is there when `None`
    pub groups: Option<Vec<u16>>,
    pub reasons: Vec<(String, u32)>,
    pub note: RefCell<Option<Note>>,
    /// The camera of the console, and what it has just taken
    pub seeing: Seeing,
    pub shot: RefCell<Option<Shot>>,
    /// Somebody blows into the microphone, so hard; `None`: there is none
    pub breath: Option<i16>,
    /// What pages and toys have written down for themselves
    pub kept: Vec<(u8, Vec<u8>)>,
    pub ringing: Option<Clock>,
    pub way: Option<(u8, Option<u32>)>,
    /// The timer and the alarm. Only the timer rings.
    pub wakes: [Option<Wake>; 2],
    /// Films on the card, path and size
    pub films: Vec<(String, u32)>,
    /// What becomes of the next one that is opened
    pub reel: crate::model::Screen,
    /// The one that is open, and whether it is looked through
    pub film: Option<(crate::model::Screen, bool)>,
    pub stamp: u32,
    /// Sticky notes on the song that plays
    pub slips: Option<Slips>,
    /// The covers of these albums are still on their way.
    pub late: Vec<u32>,
    /// Not even the colours of the late ones are known.
    pub plain: bool,
    /// The songs have arrived but the worker has not returned the playlists yet.
    pub lists_pending: bool,
    saved_queue: u32,
    /// More albums than are made up: the same ones again and again
    crowd: Option<u32>,
    typed: String,
    /// Artists, albums, songs, as the library gives them
    found: Vec<Kind>,
    by_name: Vec<u32>,
    albums: Vec<Group>,
    artists: Vec<Group>,
    genres: Vec<Group>,
    lists: Vec<Group>,
    /// Songs whose files are in the tin of the drawer
    pub thrown: Vec<u32>,
    recent: Vec<u32>,
    stars: Vec<u32>,
    song_heads: Vec<Head>,
    album_heads: Vec<Head>,
    artist_heads: Vec<Head>,
    genre_heads: Vec<Head>,
}
impl Default for Demo {
    fn default() -> Self {
        Self::new()
    }
}
impl Demo {
    pub fn new() -> Demo {
        let mut r = Rng::new(7);
        let mut songs = Vec::new();
        let mut albums = Vec::new();
        let (mut korean, mut latin, mut long) = (0, 0, 0);
        for (a, &(name, artist, ..)) in ALBUMS.iter().enumerate() {
            let home = a as u32 == HOME;
            let n = if home { 12 } else { 8 + r.below(7) };
            let mut ids = Vec::new();
            for t in 0..n {
                ids.push(songs.len() as u32);
                let (title, ms) = match FIRST.get(t as usize) {
                    Some(f) if home => (f.0.to_string(), f.1 * 1000),
                    _ if a == 25 && t == 2 => ("파도 소리 셋째 날".to_string(), 261_000),
                    _ if t == 4 && a % 10 == 5 => {
                        long += 1;
                        (LONG[(long - 1) % 4].to_string(), 420_000 + r.below(300_000))
                    }
                    _ if name.is_ascii() => {
                        latin += 7;
                        let (h, w) = (HOW_EN[latin % 12], WHAT_EN[latin % 13]);
                        (format!("{h} {w}"), 130_000 + r.below(190_000))
                    }
                    _ => {
                        korean += 13;
                        let (h, w) = (HOW[korean / 22 % 14], WHAT[korean % 22]);
                        (format!("{h} {w}"), 130_000 + r.below(190_000))
                    }
                };
                let format = if home { 1 } else { a % 5 };
                songs.push(Song {
                    file: format!("{:02} {title}.{}", t + 1, ["mp3", "flac", "mp3", "m4a", "flac"][format]),
                    name: title,
                    artist: artist.to_string(),
                    album: a as u32,
                    track: t as u16 + 1,
                    ms,
                    starred: home && t < 2 || r.below(12) == 0,
                    broken: false,
                    format: ["MP3 320k", "FLAC 24/96", "MP3 V0", "AAC 256k", "FLAC 16/44"][format],
                    folder: if name.is_ascii() { 2 } else { 1 + 3 * (a % 9 == 0) as u32 },
                });
            }
            albums.push(Group { name: name.to_string(), songs: ids });
        }
        songs[albums[25].songs[5] as usize].broken = true;
        let mut settings = [0; Setting::ALL.len()];
        for (s, v) in
            [(Setting::Clicks, 1), (Setting::Depth, 2), (Setting::Tilt, 1), (Setting::Dim, 60), (Setting::Motion, 1)]
        {
            settings[s as usize] = v;
        }
        settings[Setting::Opening as usize] = 2;
        settings[Setting::LidKeys as usize] = 1;
        settings[Setting::PauseOnUnplug as usize] = 1;
        settings[Setting::Leaflets as usize] = 0xFFFF;
        let mut d = Demo {
            time: 72.0,
            state: Playing::Yes,
            ms: 72_000,
            cover: true,
            picture: None,
            ab: (None, None),
            languages: Vec::from([1, 2]),
            shuffle: false,
            repeat: 0,
            credits: Default::default(),
            status: Status {
                date: Date { year: 2026, month: 12, day: 24, hour: 21, min: 14, sec: 0 },
                battery: 4,
                plug: true,
                loud: 38,
                language: 1,
                ..Status::default()
            },
            settings,
            gains: [0; BANDS],
            duties: [0; BUTTONS],
            songs,
            queue: Vec::new(),
            tape: false,
            at: 3,
            lines: WORDS.iter().map(|&(ms, t)| Line { ms: Some(ms), text: t.to_string() }).collect(),
            lyrics: true,
            groups: None,
            reasons: Vec::new(),
            note: RefCell::new(None),
            seeing: Seeing::Off,
            shot: RefCell::new(None),
            breath: None,
            kept: Vec::new(),
            ringing: None,
            way: None,
            wakes: [None; 2],
            films: Vec::new(),
            reel: Default::default(),
            film: None,
            stamp: 1,
            slips: None,
            late: Vec::new(),
            plain: false,
            lists_pending: false,
            saved_queue: 0,
            crowd: None,
            typed: String::new(),
            found: Vec::new(),
            by_name: Vec::new(),
            albums,
            artists: Vec::new(),
            genres: Vec::new(),
            lists: Vec::new(),
            thrown: Vec::new(),
            recent: Vec::new(),
            stars: Vec::new(),
            song_heads: Vec::new(),
            album_heads: Vec::new(),
            artist_heads: Vec::new(),
            genre_heads: Vec::new(),
        };
        let row = |songs: &[u32]| songs.iter().map(|&song| Queued { song, pushed: false }).collect::<Vec<_>>();
        d.queue = row(&d.albums[25].songs[..3]);
        d.queue.extend(row(&d.albums[HOME as usize].songs));
        d.queue.extend(row(&d.albums[2].songs));
        for (i, song) in [d.albums[11].songs[1], d.albums[29].songs[0]].into_iter().enumerate() {
            d.queue.insert(4 + i, Queued { song, pushed: true });
        }
        d.lists = LISTS
            .iter()
            .enumerate()
            .map(|(i, n)| Group {
                name: n.to_string(),
                songs: (0..9 + 7 * i as u32).map(|k| (k * 37 + i as u32 * 101) % d.songs.len() as u32).collect(),
            })
            .collect();
        d.recent = (0..24).map(|i| (i * 53 + 11) % d.songs.len() as u32).collect();
        d.sort();
        d
    }
    /// A card without music
    pub fn empty() -> Demo {
        let mut d = Demo::new();
        d.songs.clear();
        d.queue.clear();
        d.albums.clear();
        d.lists.clear();
        d.recent.clear();
        (d.state, d.ms, d.at, d.lyrics, d.cover) = (Playing::Nothing, 0, 0, false, false);
        d.sort();
        d
    }
    /// As many songs as somebody may have; names repeat.
    pub fn large(songs: usize) -> Demo {
        let mut d = Demo::new();
        let n = d.songs.len();
        for i in n..songs {
            let s = d.songs[i % n].clone();
            d.albums[s.album as usize].songs.push(i as u32);
            d.songs.push(s);
        }
        d.sort();
        d
    }
    /// So many albums, for the record boxes: the made-up ones again and again, not sorted, but evenly under the letters.
    /// Songs and artists stay as they are.
    pub fn crowd(albums: u32) -> Demo {
        const HEADS: [&str; 18] =
            ["ㄱ", "ㄴ", "ㄷ", "ㄹ", "ㅁ", "ㅂ", "ㅅ", "ㅇ", "ㅈ", "ㅊ", "ㅋ", "ㅌ", "ㅍ", "ㅎ", "A", "M", "S", "#"];
        let mut d = Demo::new();
        d.crowd = Some(albums);
        d.album_heads = HEADS
            .iter()
            .enumerate()
            .map(|(i, letter)| Head { letter, row: i as u32 * albums / HEADS.len() as u32 })
            .collect();
        d
    }
    /// The song that plays, if any
    pub fn song(&self) -> Option<u32> {
        self.queue.get(self.at).filter(|_| self.state != Playing::Nothing).map(|q| q.song)
    }
    /// Types something into the search.
    pub fn search(&mut self, typed: &str) {
        self.typed = typed.to_string();
        let want: String = hangul::keys(&typed.to_lowercase()).into_iter().filter(|c| *c != ' ').collect();
        let fits = |name: &str| {
            let small = name.to_lowercase();
            let keys: String = hangul::keys(&small).into_iter().filter(|c| *c != ' ').collect();
            let firsts: String = small.chars().filter_map(hangul::first).collect();
            keys.contains(&want) || firsts.contains(&want)
        };
        self.found = Vec::new();
        if !want.is_empty() {
            let all = |n: usize| 0..n as u32;
            let artists = all(self.artists.len()).filter(|&i| fits(&self.artists[i as usize].name)).map(Kind::Artist);
            let albums = all(self.albums.len()).filter(|&i| fits(&self.albums[i as usize].name)).map(Kind::Album);
            let songs = self.by_name.iter().copied().filter(|&i| {
                let s = &self.songs[i as usize];
                fits(&s.name) || fits(&s.artist)
            });
            self.found = artists.chain(albums).chain(songs.map(Kind::Song)).collect();
        }
        self.stamp += 1;
    }
    /// Time goes by: the song, the loudness, the clock.
    pub fn pass(&mut self, ms: u32) {
        self.film_pass(ms);
        let clock = self.status.date.seconds() * 1000 + (self.time * 1000.0) as i64 % 1000;
        if self.state == Playing::Yes {
            self.time += ms as f64 / 1000.0;
            self.ms += ms;
            if self.ms >= self.now().len_ms {
                let over = self.tape && self.at + 1 == self.queue.len();
                self.obey(&Intent::Next);
                if over {
                    self.state = Playing::Paused;
                }
            }
        }
        self.status.date = Date::from_seconds((clock + ms as i64) / 1000);
        if let Some(t) = &mut self.wakes[0] {
            t.at = t.at.saturating_sub(ms);
            if t.at == 0 {
                (self.wakes[0], self.ringing) = (None, Some(Clock::Timer));
            }
        }
    }
    /// What the player would do.
    pub fn obey(&mut self, i: &Intent) {
        match *i {
            Intent::Wake(which, w) => self.wakes[which as usize] = w,
            Intent::Film(ref f) => self.film_obey(f),
            Intent::Play(Shelf::Queue, row) => self.start(row as usize),
            Intent::Play(s, row) => {
                self.tape = false;
                let song = self.row(s, row).map(|r| r.kind);
                let all = (0..self.rows(s)).filter_map(|i| self.row(s, i).map(|r| r.kind));
                self.queue =
                    all.filter_map(|k| if let Kind::Song(song) = k { Some(song) } else { None }).map(one).collect();
                let at = self.queue.iter().position(|q| Some(Kind::Song(q.song)) == song);
                self.start(at.unwrap_or(0));
            }
            Intent::PlayPicked(ref songs) if !songs.is_empty() => {
                self.tape = false;
                self.shuffle = false;
                if self.repeat == 2 {
                    self.repeat = 0;
                }
                self.queue = songs.iter().copied().map(one).collect();
                self.start(0);
            }
            Intent::PlaySide(ref songs, at) => {
                self.queue = songs.iter().copied().map(one).collect();
                self.start(at as usize);
                self.tape = true;
            }
            Intent::Relist(ref songs) if self.tape && !songs.is_empty() => {
                let (at, here) = (self.at, self.song());
                self.queue = songs.iter().copied().map(one).collect();
                let new = (0..songs.len()).filter(|&i| Some(songs[i]) == here).min_by_key(|i| i.abs_diff(at));
                match new {
                    Some(i) => self.at = i,
                    None => self.start(at.min(songs.len() - 1)),
                }
            }
            Intent::PlayAll(s, mixed) => {
                self.shuffle = mixed;
                self.obey(&Intent::Play(s, 0));
            }
            Intent::Toggle => {
                self.state = match self.state {
                    Playing::Yes => Playing::Paused,
                    Playing::Paused => Playing::Yes,
                    other => other,
                }
            }
            Intent::Next => self.start(if self.at + 1 < self.queue.len() { self.at + 1 } else { 0 }),
            Intent::Prev => self.start(self.at.saturating_sub((self.ms < 3000) as usize)),
            Intent::Seek(ms) => self.ms = ms.min(self.now().len_ms),
            Intent::SeekBy(by) => self.ms = self.ms.saturating_add_signed(by).min(self.now().len_ms),
            Intent::Push(song, true) => {
                let behind = self.queue.iter().skip(self.at + 1).take_while(|q| q.pushed).count();
                let to = (self.at + 1 + behind).min(self.queue.len());
                self.queue.insert(to, Queued { song, pushed: true });
            }
            Intent::Push(song, false) => self.queue.retain(|q| !(q.pushed && q.song == song)),
            Intent::Append(s, row) => {
                if let Some(Row { kind: Kind::Song(song), .. }) = self.row(s, row) {
                    self.queue.push(one(song));
                }
            }
            Intent::Star(song, on) => {
                if let Some(s) = self.songs.get_mut(song as usize) {
                    s.starred = on;
                }
                self.sort_stars();
            }
            Intent::Remove(row) if row as usize != self.at && (row as usize) < self.queue.len() => {
                self.queue.remove(row as usize);
                self.at -= ((row as usize) < self.at) as usize;
            }
            Intent::Move(from, to) if from.max(to) < self.queue.len() as u32 => {
                let playing = self.at;
                let q = self.queue.remove(from as usize);
                self.queue.insert(to as usize, q);
                self.at = match playing {
                    p if p == from as usize => to as usize,
                    p => {
                        p - ((from as usize) < p) as usize
                            + (to as usize <= p - ((from as usize) < p) as usize) as usize
                    }
                };
            }
            Intent::ClearQueue => {
                self.queue = self.queue.get(self.at).copied().into_iter().collect();
                self.at = 0;
            }
            Intent::NewList(ref name, queue) => {
                let songs = if queue { self.queue.iter().map(|q| q.song).collect() } else { Vec::new() };
                let name = self.other_name(name, None);
                self.lists.push(Group { name, songs });
                if queue {
                    self.saved_queue = self.saved_queue.wrapping_add(1);
                }
            }
            Intent::SavePicked(ref name, ref picked) => {
                let name = self.other_name(name, None);
                self.lists.push(Group { name, songs: picked.clone() });
            }
            Intent::ListName(i, ref name) => {
                let name = self.other_name(name, Some(i));
                if let Some(l) = self.lists.get_mut(i as usize) {
                    l.name = name;
                }
            }
            Intent::ListRemove(i, row) => {
                if let Some(l) = self.lists.get_mut(i as usize).filter(|l| (row as usize) < l.songs.len()) {
                    l.songs.remove(row as usize);
                }
            }
            Intent::ListMove(i, from, to) => {
                if let Some(l) = self.lists.get_mut(i as usize).filter(|l| (from.max(to) as usize) < l.songs.len()) {
                    let song = l.songs.remove(from as usize);
                    l.songs.insert(to as usize, song);
                }
            }
            Intent::ListAdd(i, ref songs) => {
                if let Some(l) = self.lists.get_mut(i as usize) {
                    l.songs.extend(songs);
                }
            }
            Intent::ListThrow(i) if (i as usize) < self.lists.len() => {
                self.lists.remove(i as usize);
            }
            Intent::Throw(id) => {
                if self.song() == Some(id) {
                    self.obey(&Intent::Next);
                }
                let at = self.queue.get(self.at).copied();
                self.queue.retain(|q| q.song != id);
                self.at = self.queue.iter().position(|&q| Some(q) == at).unwrap_or(0);
                self.lists.iter_mut().for_each(|l| l.songs.retain(|&s| s != id));
                self.thrown.push(id);
            }
            Intent::Rename(id, ref name) => {
                if let Some(s) = self.songs.get_mut(id as usize) {
                    s.file = format!("{name}{}", &s.file[stem(&s.file).len()..]);
                }
            }
            Intent::Shuffle(on) => self.shuffle = on,
            Intent::Repeat(how) => self.repeat = how,
            Intent::Ab => {
                self.ab = match self.ab {
                    (None, _) => (Some(self.ms), None),
                    (a, None) => (a, Some(self.ms)),
                    _ => (None, None),
                }
            }
            Intent::Sleep(m) => (self.status.sleep, self.status.after_song) = (m, false),
            Intent::SleepAfterSong => (self.status.sleep, self.status.after_song) = (None, true),
            Intent::Search(ref typed) => self.search(typed),
            Intent::Set(s, v) => {
                self.settings[s as usize] = v;
                if s == Setting::Language {
                    self.sort();
                }
            }
            Intent::Gains(g) => self.gains = g,
            Intent::Duty(b, d) => self.duties[b as usize] = d,
            Intent::Credit(_) | Intent::Record(_) => {}
            Intent::Rescan => self.status.scan = Some((312, 1204)),
            _ => {}
        }
        self.stamp += 1;
    }
    fn start(&mut self, at: usize) {
        if at < self.queue.len() {
            (self.at, self.ms, self.state, self.ab) = (at, 0, Playing::Yes, (None, None));
        }
    }
    /// In the language of the screens
    fn order(&self) -> Order {
        let tongue = self.settings[Setting::Language as usize].max(1) as usize - 1;
        Order::new(Order::of(tongue), Readings::None)
    }
    /// Puts everything into the order the shelves show. After changes in `songs` and in the language. Only the albums stay as
    /// they are, in Korean order: their covers hang on their numbers.
    pub fn sort(&mut self) {
        let order = &self.order();
        let mut names: Vec<(Vec<u8>, u32)> =
            self.songs.iter().enumerate().map(|(i, s)| (key(order, &s.name), i as u32)).collect();
        names.sort();
        self.by_name = names.into_iter().map(|n| n.1).collect();
        self.artists = Vec::new();
        for (i, s) in self.songs.iter().enumerate().filter(|(_, s)| !s.artist.is_empty()) {
            match self.artists.iter_mut().find(|a| a.name == s.artist) {
                Some(a) => a.songs.push(i as u32),
                None => self.artists.push(Group { name: s.artist.clone(), songs: alloc::vec![i as u32] }),
            }
        }
        self.artists.sort_by_key(|a| key(order, &a.name));
        self.genres = Vec::new();
        for (g, name) in GENRES.iter().enumerate() {
            let in_it = |s: &Song| s.album as usize % GENRES.len() == g;
            let songs: Vec<u32> = (0..).zip(&self.songs).filter(|(_, s)| in_it(s)).map(|(i, _)| i).collect();
            if !songs.is_empty() {
                self.genres.push(Group { name: name.to_string(), songs });
            }
        }
        self.genres.sort_by_key(|g| (g.name.is_empty(), key(order, &g.name)));
        let songs = &self.songs;
        self.song_heads = heads(order, self.by_name.iter().map(|&i| songs[i as usize].name.as_str()));
        self.album_heads = heads(order, self.albums.iter().map(|a| a.name.as_str()));
        self.artist_heads = heads(order, self.artists.iter().map(|a| a.name.as_str()));
        self.genre_heads = heads(order, self.genres.iter().map(|a| a.name.as_str()));
        self.sort_stars();
    }
    fn sort_stars(&mut self) {
        self.stars = self.by_name.iter().copied().filter(|&i| self.songs[i as usize].starred).collect();
    }
    fn songs_of(&self, s: Shelf) -> &[u32] {
        match s {
            Shelf::Songs => &self.by_name,
            Shelf::Stars => &self.stars,
            Shelf::Recent => &self.recent,
            Shelf::Album(i) => self.albums.get(i as usize).map_or(&[], |g| &g.songs),
            Shelf::Artist(i) => self.artists.get(i as usize).map_or(&[], |g| &g.songs),
            Shelf::Genre(i) => self.genres.get(i as usize).map_or(&[], |g| &g.songs),
            Shelf::List(i) => self.lists.get(i as usize).map_or(&[], |g| &g.songs),
            _ => &[],
        }
    }
    fn folders_in(&self, i: u32) -> impl Iterator<Item = u32> + '_ {
        (0..FOLDERS.len() as u32).filter(move |&k| FOLDERS[k as usize].1 == Some(i) && !self.songs.is_empty())
    }
    /// The name, or with a number behind it if another list has it
    fn other_name(&self, name: &str, mine: Option<u32>) -> String {
        let taken = |n: &str| (0..).zip(&self.lists).any(|(i, l)| Some(i) != mine && l.name == n);
        let more = (2..).map(|k| format!("{name} {k}"));
        core::iter::once(name.to_string()).chain(more).find(|n| !taken(n)).unwrap_or_default()
    }
    fn in_folder(&self, i: u32) -> impl Iterator<Item = u32> + '_ {
        (0..self.songs.len() as u32).filter(move |&k| self.songs[k as usize].folder == i && !self.thrown.contains(&k))
    }
    fn song_row(&self, i: u32) -> Option<Row<'_>> {
        let s = self.songs.get(i as usize)?;
        Some(Row {
            kind: Kind::Song(i),
            name: &s.name,
            note: &s.artist,
            ms: s.ms,
            count: 0,
            number: 0,
            starred: s.starred,
            pushed: self.queue.iter().skip(self.at + 1).any(|q| q.pushed && q.song == i),
            playing: self.song() == Some(i),
            past: false,
            broken: s.broken,
        })
    }
    fn group_row<'a>(&'a self, kind: Kind, name: &'a str, note: &'a str, songs: &[u32]) -> Row<'a> {
        Row {
            kind,
            name,
            note,
            ms: songs.iter().map(|&i| self.songs[i as usize].ms).sum(),
            count: songs.len() as u32,
            number: 0,
            starred: false,
            pushed: false,
            playing: self.song().is_some_and(|p| songs.contains(&p)),
            past: false,
            broken: false,
        }
    }
}
fn one(song: u32) -> Queued {
    Queued { song, pushed: false }
}
/// What a name is sorted by; the first byte is its shelf.
fn key(order: &Order, name: &str) -> Vec<u8> {
    let mut key = Vec::new();
    order.key(name, &mut key);
    key
}
fn heads<'a>(order: &Order, names: impl Iterator<Item = &'a str>) -> Vec<Head> {
    let shelves = ft_text::order::names(order.number());
    let mut v: Vec<Head> = Vec::new();
    for (row, name) in names.enumerate() {
        let letter = shelves[order.shelf(name) as usize];
        if v.last().map(|h| h.letter) != Some(letter) {
            v.push(Head { letter, row: row as u32 });
        }
    }
    v
}
/// 0 to 1, falls after every beat; `rate` beats a second
fn beat(time: f64, rate: f64, fall: f32) -> f32 {
    let t = time * rate;
    libm::expf(-(t - libm::floor(t)) as f32 * fall)
}

impl Demo {
    fn film_obey(&mut self, f: &crate::model::Film) {
        use crate::model::{Film, Reeling, Screen};
        if let Film::Open { from_ms, sound, force, .. } = f {
            let mut s = Screen { ms: *from_ms, sound: *sound, ..self.reel.clone() };
            if *force && s.state == Reeling::Heavy {
                s.state = Reeling::Opening;
            }
            self.film = Some((s, false));
            return;
        }
        let Some((s, looks)) = &mut self.film else { return };
        match *f {
            Film::Run(on) if matches!(s.state, Reeling::Still | Reeling::Runs | Reeling::Over) => {
                (s.ms, *looks) = (if s.state == Reeling::Over { 0 } else { s.ms }, false);
                s.state = if on { Reeling::Runs } else { Reeling::Still };
            }
            Film::Seek(ms) | Film::Look(ms) => {
                (s.ms, *looks) = (ms.min(s.len_ms), matches!(f, Film::Look(_)));
                if s.state == Reeling::Over {
                    s.state = Reeling::Still;
                }
            }
            Film::Sound(n) => s.sound = n,
            Film::Close => self.film = None,
            _ => {}
        }
    }
    fn film_pass(&mut self, ms: u32) {
        use crate::model::Reeling;
        let Some((s, looks)) = &mut self.film else { return };
        match s.state {
            Reeling::Opening => (s.state, s.seen) = (Reeling::Still, true),
            Reeling::Runs if !*looks => {
                s.ms = (s.ms + ms).min(s.len_ms);
                if s.ms == s.len_ms {
                    s.state = Reeling::Over;
                }
            }
            _ => {}
        }
    }
}
impl Model for Demo {
    fn credits(&self) -> crate::model::Credits {
        self.credits
    }
    fn languages(&self) -> &[u8] {
        &self.languages
    }
    fn films(&self) -> usize {
        self.films.len()
    }
    fn film_file(&self, i: usize) -> Option<(&str, u32)> {
        self.films.get(i).map(|f| (f.0.as_str(), f.1))
    }
    fn film(&self) -> Option<&crate::model::Screen> {
        self.film.as_ref().map(|f| &f.0)
    }
    fn kept(&self, page: u8) -> &[u8] {
        self.kept.iter().rev().find(|k| k.0 == page).map_or(&[], |k| &k.1)
    }
    fn status(&self) -> Status {
        self.status
    }
    fn picture(&self) -> Option<&[u8]> {
        self.picture.as_deref()
    }
    fn jacket(&self, album: bool) -> Option<(u64, bool)> {
        let id = if album { self.now().album? } else { self.song()? };
        Some((id as u64, false))
    }
    fn now(&self) -> Now<'_> {
        let Some(id) = self.song() else { return Now::default() };
        let s = &self.songs[id as usize];
        Now {
            state: self.state,
            id,
            album: Some(s.album).filter(|&a| (a as usize) < self.albums.len()),
            title: &s.name,
            artist: &s.artist,
            album_name: self.albums.get(s.album as usize).map_or("", |a| &a.name),
            ms: self.ms,
            len_ms: s.ms,
            starred: s.starred,
            ab: self.ab,
            format: s.format,
            cover: self.cover && ALBUMS.get(s.album as usize).is_some_and(|a| matches!(a.3, Is(_))),
        }
    }
    fn shuffle(&self) -> bool {
        self.shuffle
    }
    fn repeat(&self) -> u8 {
        self.repeat
    }
    fn slips(&self) -> Option<&Slips> {
        self.slips.as_ref()
    }
    fn stamp(&self) -> u32 {
        self.stamp
    }
    fn rows(&self, s: Shelf) -> u32 {
        match s {
            Shelf::Albums => self.crowd.unwrap_or(self.albums.len() as u32),
            Shelf::Artists => self.artists.len() as u32,
            Shelf::Genres => self.genres.len() as u32,
            Shelf::Lists => self.lists.len() as u32,
            Shelf::Folder(i) => (self.folders_in(i).count() + self.in_folder(i).count()) as u32,
            Shelf::Queue => self.queue.len() as u32,
            Shelf::Found => self.found.len() as u32,
            s => self.songs_of(s).len() as u32,
        }
    }
    fn row(&self, s: Shelf, i: u32) -> Option<Row<'_>> {
        let k = i as usize;
        match s {
            Shelf::Albums => {
                let a = self.albums.get(k)?;
                Some(self.group_row(Kind::Album(i), &a.name, ALBUMS[k].1, &a.songs))
            }
            Shelf::Artists => self.artists.get(k).map(|a| self.group_row(Kind::Artist(i), &a.name, "", &a.songs)),
            Shelf::Genres => self.genres.get(k).map(|a| self.group_row(Kind::Genre(i), &a.name, "", &a.songs)),
            Shelf::Lists => self.lists.get(k).map(|a| self.group_row(Kind::List(i), &a.name, "", &a.songs)),
            Shelf::Folder(f) => {
                let n = self.folders_in(f).count();
                match self.folders_in(f).nth(k) {
                    Some(j) => {
                        let songs: Vec<u32> = self.in_folder(j).collect();
                        Some(self.group_row(Kind::Folder(j), FOLDERS[j as usize].0, "", &songs))
                    }
                    None => self.in_folder(f).nth(k - n).and_then(|i| self.song_row(i)),
                }
            }
            Shelf::Queue => {
                let q = self.queue.get(k)?;
                Some(Row { pushed: q.pushed, playing: k == self.at, past: k < self.at, ..self.song_row(q.song)? })
            }
            Shelf::Found => match *self.found.get(k)? {
                Kind::Album(i) => self.row(Shelf::Albums, i),
                Kind::Artist(i) => self.row(Shelf::Artists, i),
                Kind::Song(i) => self.song_row(i),
                _ => None,
            },
            Shelf::Album(_) => {
                let song = *self.songs_of(s).get(k)?;
                Some(Row { number: self.songs[song as usize].track, ..self.song_row(song)? })
            }
            s => self.song_row(*self.songs_of(s).get(k)?),
        }
    }
    fn title(&self, s: Shelf) -> (&str, &str, u32) {
        let ms = |songs: &[u32]| songs.iter().fold(0u32, |n, &i| n.saturating_add(self.songs[i as usize].ms));
        match s {
            Shelf::Album(i) => match self.albums.get(i as usize) {
                Some(a) => (&a.name, ALBUMS[i as usize].1, ms(&a.songs)),
                None => ("", "", 0),
            },
            Shelf::Artist(i) => self.artists.get(i as usize).map_or(("", "", 0), |a| (&a.name, "", ms(&a.songs))),
            Shelf::Genre(i) => self.genres.get(i as usize).map_or(("", "", 0), |a| (&a.name, "", ms(&a.songs))),
            Shelf::List(i) => self.lists.get(i as usize).map_or(("", "", 0), |a| (&a.name, "", ms(&a.songs))),
            // the root has no name, like in the real library
            Shelf::Folder(0) => ("", "", 0),
            Shelf::Folder(i) => (FOLDERS.get(i as usize).map_or("", |f| f.0), "", 0),
            Shelf::Queue => {
                let rest = self.queue.iter().skip(self.at).map(|q| self.songs[q.song as usize].ms).sum();
                ("", "", rest)
            }
            s => ("", "", ms(self.songs_of(s))),
        }
    }
    fn heads(&self, s: Shelf) -> &[Head] {
        match s {
            Shelf::Albums => &self.album_heads,
            Shelf::Songs => &self.song_heads,
            Shelf::Artists => &self.artist_heads,
            Shelf::Genres => &self.genre_heads,
            _ => &[],
        }
    }
    fn album(&self, i: u32) -> Option<Album<'_>> {
        let late = self.late.contains(&i);
        let i = match self.crowd {
            Some(n) => (i < n).then(|| i * 17 % ALBUMS.len() as u32)?,
            None => i,
        };
        let a = self.albums.get(i as usize)?;
        let (name, artist, year, art) = ALBUMS[i as usize];
        Some(Album {
            name,
            artist,
            year,
            songs: a.songs.len() as u32,
            ms: a.songs.iter().map(|&i| self.songs[i as usize].ms).sum(),
            cover: match art {
                _ if late && self.plain => Cover::Coming(None),
                _ if late => Cover::Coming(Some([[196, 84, 60], [240, 220, 170]])),
                Is(p) => Cover::Here(Tex::asset(art::DEMO, p)),
                Soon if i % 2 == 0 => Cover::Coming(Some([[58, 96, 120], [232, 206, 160]])),
                Soon => Cover::Coming(None),
                No => Cover::None { seed: i.wrapping_mul(0x9E37_79B9) },
            },
        })
    }
    fn find(&self, s: Shelf, k: Kind) -> Option<u32> {
        match (s, k) {
            (Shelf::Queue, Kind::Song(i)) if self.song() == Some(i) => Some(self.at as u32),
            (Shelf::Albums, Kind::Album(i)) if (i as usize) < self.albums.len() => Some(i),
            (Shelf::Albums, Kind::Song(i)) => self.songs.get(i as usize).map(|s| s.album),
            (Shelf::Artists, Kind::Song(i)) => self.artists.iter().position(|a| a.songs.contains(&i)).map(|i| i as u32),
            (s, k) => (0..self.rows(s)).find(|&i| self.row(s, i).is_some_and(|r| r.kind == k)),
        }
    }
    fn up(&self, s: Shelf) -> Option<Shelf> {
        match s {
            Shelf::Album(_) => Some(Shelf::Albums),
            Shelf::Artist(_) => Some(Shelf::Artists),
            Shelf::Genre(_) => Some(Shelf::Genres),
            Shelf::List(_) => Some(Shelf::Lists),
            Shelf::Folder(i) => FOLDERS.get(i as usize)?.1.map(Shelf::Folder),
            _ => None,
        }
    }
    fn makes_lists(&self) -> bool {
        !self.lists_pending && !self.songs.is_empty()
    }
    fn saved_queue(&self) -> u32 {
        self.saved_queue
    }
    fn changes(&self, list: u32) -> bool {
        (list as usize) < self.lists.len()
    }
    fn movable(&self, song: u32) -> Option<&str> {
        self.songs.get(song as usize).map(|s| stem(&s.file))
    }
    fn free(&self, song: u32, name: &str) -> bool {
        let Some(s) = self.songs.get(song as usize) else { return false };
        let taken = |i: u32| stem(&self.songs[i as usize].file).eq_ignore_ascii_case(name);
        !name.is_empty() && name.chars().count() < 250 && !self.in_folder(s.folder).any(taken)
    }
    fn homes(&self, song: u32) -> [Option<Shelf>; 3] {
        let k = Kind::Song(song);
        let (artist, album) = (self.find(Shelf::Artists, k), self.find(Shelf::Albums, k));
        let folder = self.songs.get(song as usize).map(|s| Shelf::Folder(s.folder));
        [artist.map(Shelf::Artist), album.map(Shelf::Album), folder]
    }
    fn typed(&self) -> &str {
        &self.typed
    }
    fn found(&self) -> [u32; 3] {
        let mut n = [0; 3];
        for h in &self.found {
            n[match h {
                Kind::Album(_) => 1,
                Kind::Artist(_) => 2,
                _ => 0,
            }] += 1;
        }
        n
    }
    fn setting(&self, s: Setting) -> i32 {
        self.settings[s as usize]
    }
    fn lyrics(&self) -> Option<&[Line]> {
        (self.lyrics && self.song().is_some()).then_some(&self.lines[..])
    }
    fn needle(&self) -> [f32; 2] {
        if self.state != Playing::Yes {
            return [0.0; 2];
        }
        let sway = libm::sinf((self.time * 1.7) as f32) * 0.08;
        let l = 0.28 + 0.42 * beat(self.time, 1.9, 4.0) + 0.14 * beat(self.time, 3.8, 7.0);
        [(l + sway).clamp(0.0, 1.0), (l - sway).clamp(0.0, 1.0)]
    }
    fn bands(&self) -> [f32; 24] {
        if self.state != Playing::Yes {
            return [0.0; 24];
        }
        core::array::from_fn(|i| {
            let x = i as f32 / 23.0;
            let low = beat(self.time, 1.9, 4.0) * (1.0 - x) * (1.0 - x);
            let high = beat(self.time + 0.26, 3.8, 8.0) * x * 0.45;
            let wave = 0.5 + 0.5 * libm::sinf((self.time * (1.1 + i as f64 * 0.37)) as f32 + i as f32 * 2.1);
            (0.12 + 0.5 * low + high + 0.36 * wave * (1.0 - 0.6 * x)).clamp(0.0, 1.0)
        })
    }
    fn wave(&self) -> [[u8; WAVE]; 2] {
        if self.state != Playing::Yes {
            return [[128; WAVE]; 2];
        }
        let loud = 20.0 + 60.0 * self.needle()[0];
        [0.31, 0.27].map(|f| {
            core::array::from_fn(|i| {
                let x = i as f32;
                let v =
                    libm::sinf(x * f + self.time as f32 * 9.0) + 0.5 * libm::sinf(x * f * 2.7 + self.time as f32 * 5.0);
                (128.0 + loud * v) as u8
            })
        })
    }
    fn duties(&self) -> [u8; BUTTONS] {
        self.duties
    }
    fn gains(&self, eq: i32) -> [i8; BANDS] {
        match eq {
            0 => [0; BANDS],
            OWN => self.gains,
            n => core::array::from_fn(|i| ((i as i32 * 5 + n * 7) % 25 - 12) as i8),
        }
    }
    fn ready(&self, group: u16) -> bool {
        self.groups.as_ref().is_none_or(|g| g.contains(&group))
    }
    fn left_out(&self) -> &[(String, u32)] {
        &self.reasons
    }
    fn wake(&self, which: Clock) -> Option<Wake> {
        self.wakes[which as usize]
    }
    fn ringing(&self) -> Option<Clock> {
        self.ringing
    }
    fn way(&self) -> Option<(u8, Option<u32>)> {
        self.way
    }
    fn note(&self) -> Option<Note> {
        self.note.borrow_mut().take()
    }
    fn eye(&self) -> Seeing {
        self.seeing
    }
    fn shot(&self) -> Option<Shot> {
        self.shot.borrow_mut().take()
    }
    /// What a picture's time holds: rushing air, the same every time
    fn ear(&self, out: &mut Vec<i16>) -> u32 {
        let Some(hard) = self.breath else { return 0 };
        let mut seed = 7u32;
        for _ in 0..13 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            out.extend([((seed >> 16) as i32 * hard as i32 / 32768 - hard as i32) as i16; 21]);
        }
        0
    }
    fn info(&self, song: u32) -> Info<'_> {
        let Some(s) = self.songs.get(song as usize) else { return Info::default() };
        let (album, _, year, _) = ALBUMS[s.album as usize];
        Info {
            title: &s.name,
            artist: &s.artist,
            album,
            year,
            track: s.track,
            ms: s.ms,
            kbps: s.format.rsplit([' ', 'k']).find_map(|n| n.parse().ok()).unwrap_or(1411),
            format: s.format,
            folder: ["/", "/가요", "/Albums", "/녹음", "/가요/2009 겨울"][s.folder as usize],
            file: &s.file,
        }
    }
    fn song_of(&self, line: &str, _: &str, _: Option<u32>) -> Option<u32> {
        (0..self.songs.len() as u32).find(|&i| self.file_of(i).0 == line)
    }
}
fn stem(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |f| f.0)
}
/// The notes there are, one of each
pub fn notes() -> Vec<Note> {
    let song = || "비 오는 새벽".to_string();
    alloc::vec![
        Note::Skipped(song(), Error::Bad("frame")),
        Note::Skipped(song(), Error::Missing),
        Note::Skipped(song(), Error::Unsupported("kind")),
        Note::Skipped(song(), Error::Unsupported(why::LOCKED)),
        Note::Skipped(song(), Error::Unsupported(why::PIECES)),
        Note::Skipped(song(), Error::Io(0)),
        Note::Skipped(song(), Error::TooBig),
        Note::Skipped(song(), Error::TooHeavy),
        Note::GaveUp,
        Note::Much,
        Note::Heavy,
        Note::Way(41, Some(80_000)),
        Note::Way(63, None),
        Note::Silent,
        Note::PlugOut,
        Note::RemoteMic,
        Note::RemoteUnavailable,
        Note::Lid,
        Note::CardFull,
        Note::CardLocked,
        Note::CardGone,
        Note::Scanned(12, 3),
        Note::Scanned(1, 0),
        Note::Scanned(0, 1),
        Note::Scanned(12_345, 12_345),
        Note::TooMany,
        Note::NoRoom,
        Note::Saved,
        Note::NotDone,
        Note::NotAll(5_000),
        Note::Rings(Clock::Timer),
        Note::Rings(Clock::Alarm),
        Note::Scanned(0, 0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_moment_of_the_mock_ups() {
        let d = Demo::new();
        let n = d.now();
        assert_eq!(
            (n.title, n.artist, n.album_name, n.ms, n.len_ms),
            ("여름 끝의 버스", "오후네시", "퇴근길 모음", 72_000, 200_000)
        );
        assert_eq!(n.album, Some(HOME));
        let a = d.album(HOME).unwrap();
        assert_eq!((a.name, a.year, a.songs, a.ms), ("퇴근길 모음", 2011, 12, 48 * 60_000));
        assert_eq!(a.cover, Cover::Here(Tex::asset(art::DEMO, 0)));
        assert_eq!(d.row(Shelf::Queue, 3).unwrap().name, "여름 끝의 버스");
        assert!(d.row(Shelf::Queue, 2).unwrap().past && d.row(Shelf::Queue, 4).unwrap().pushed);
    }
    #[test]
    fn covers_of_every_kind() {
        let d = Demo::new();
        let mut here: Vec<u16> = Vec::new();
        let (mut soon, mut none) = (0, 0);
        assert_eq!(d.rows(Shelf::Albums), 40);
        for i in 0..40 {
            let a = d.album(i).unwrap();
            assert!((8..=14).contains(&a.songs));
            match a.cover {
                Cover::Here(t) => here.push(t.split().unwrap().1),
                Cover::Coming(_) => soon += 1,
                Cover::None { .. } => none += 1,
            }
        }
        here.sort();
        assert_eq!((here, soon, none), ((0..24).collect(), 8, 8));
    }
    #[test]
    fn shelves_are_sorted_and_find_their_rows() {
        let mut english = Demo::new();
        english.obey(&Intent::Set(Setting::Language, 2));
        assert!(english.song_heads[0].letter.is_ascii() && Demo::new().song_heads[0].letter == "ㄱ");
        for d in [Demo::new(), Demo::empty(), Demo::large(3000)] {
            for s in [Shelf::Albums, Shelf::Songs, Shelf::Artists] {
                let names: Vec<_> = (0..d.rows(s)).map(|i| key(&d.order(), d.row(s, i).unwrap().name)).collect();
                assert!(names.windows(2).all(|w| w[0] <= w[1]), "{s:?} {names:?}");
                let heads = d.heads(s);
                assert!(heads.windows(2).all(|w| w[0].row < w[1].row));
                let mut letters: Vec<_> = heads.iter().map(|h| h.letter).collect();
                letters.sort();
                letters.dedup();
                assert_eq!(letters.len(), heads.len(), "a letter twice in {s:?}");
            }
        }
        let d = Demo::new();
        for s in [Shelf::Album(HOME), Shelf::Queue, Shelf::Folder(0), Shelf::Folder(1), Shelf::Lists, Shelf::Stars] {
            assert!(d.rows(s) > 0, "{s:?}");
            assert!(d.row(s, d.rows(s)).is_none());
            for i in 0..d.rows(s) {
                assert!(d.find(s, d.row(s, i).unwrap().kind).is_some());
            }
        }
        assert_eq!(d.find(Shelf::Folder(0), Kind::Folder(2)), Some(1));
    }
    #[test]
    fn it_obeys() {
        let mut d = Demo::new();
        d.search("ㅇㄹ");
        assert!((0..d.rows(Shelf::Found)).any(|i| d.row(Shelf::Found, i).unwrap().name == "여름 끝의 버스"));
        d.search("없는 이름");
        assert_eq!(d.rows(Shelf::Found), 0);
        d.obey(&Intent::Next);
        assert!(d.row(Shelf::Queue, 4).unwrap().playing);
        for (from, to) in [(0, 6), (6, 0), (4, 9), (9, 4), (2, 3), (8, 7)] {
            let song = d.song();
            d.obey(&Intent::Move(from, to));
            assert_eq!(d.song(), song, "{from} {to}");
        }
        d.obey(&Intent::Play(Shelf::Album(HOME), 3));
        assert_eq!((d.now().title, d.queue.len()), ("우산은 없지만", 12));
        d.obey(&Intent::Push(7, true));
        assert!(d.row(Shelf::Queue, 4).unwrap().pushed);
        d.obey(&Intent::Remove(0));
        assert_eq!(d.now().title, "우산은 없지만");
        d.obey(&Intent::ClearQueue);
        assert_eq!((d.now().title, d.queue.len()), ("우산은 없지만", 1));
    }
}
