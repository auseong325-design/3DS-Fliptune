// SPDX-License-Identifier: GPL-3.0-only
//! What outlives the app, in one small file (`state.a` and `state.b`, see `ft_base::slots`): the settings, the song with
//! its names and its place, the queue, the place in the screens. Enough to show and to play before anything else is read.
//!
//! Contents: pieces of the form u8 name, u32 length, bytes. A damaged piece costs only itself, an unknown one (from a newer
//! version) is kept as it is, and so is an unknown setting.
use alloc::{string::String, vec::Vec};
use ft_base::slots::{Slots, DOUBTS};
use ft_base::{Error, Files, Rd, Res, Wr};
use ft_library::HOME;
use ft_media::{Place, Wrapping};
use ft_view::{
    model::{BANDS, BUTTONS, DUTIES, OWN},
    Setting,
};

const KIND: u32 = u32::from_le_bytes(*b"STA1");
/// The queue alone may take 20 KB.
const LIMIT: usize = 40_000;
/// The longest path or name that is written
const TEXT: usize = 1_000;

const SETTINGS: u8 = 1;
const SONG: u8 = 2;
const QUEUE: u8 = 3;
const PLACE: u8 = 4;
const CLOCKS: u8 = 5;

/// Every setting with its lowest, highest and first value, in the order of `Setting`.
const RULES: [(Setting, i32, i32, i32); Setting::ALL.len()] = [
    (Setting::Theme, 0, ft_view::themes::FIRST - 1 + ft_view::themes::ALL.len() as i32, ft_view::skin::SHOP),
    (Setting::Language, 0, ft_text::tongue::ALL.len() as i32, 0),
    (Setting::Letters, 0, 1, 0),
    (Setting::Clicks, 0, 3, 1),
    (Setting::Depth, 0, 4, 2),
    (Setting::Tilt, 0, 1, 1),
    (Setting::LeftHand, 0, 1, 0),
    (Setting::Dim, 0, 3600, 60),
    (Setting::LidKeys, 0, 1, 1),
    (Setting::Level, 0, 2, 0),
    (Setting::Eq, 0, OWN, 0),
    (Setting::AutoPlay, 0, 1, 0),
    (Setting::Opening, 0, 2, 2),
    (Setting::Output, 0, 1, 0),
    (Setting::Saver, 0, ft_view::scene::saver::Kind::ALL.len() as i32, 0),
    (Setting::Upper, 0, 3, 0),
    (Setting::Motion, 0, 1, 1),
    (Setting::Guise, 0, 4, 0),
    (Setting::Leaflets, 0, 0xFFFF, 0),
    (Setting::Notes, 0, 2, 0),
    (Setting::Wide, 0, 1, 0),
    (Setting::PauseOnUnplug, 0, 1, 1),
    (Setting::HeadsetRemote, 0, 1, 0),
];
/// Kept with the settings, but not one of them: how often the lid has stopped music from the speakers
const LID_STOPS: u16 = 0x100;
const LISTENING: u16 = 0x101;
const ANNOUNCED: u16 = 0x102;
/// So are the ten bands of the owner's own equalizer: this number and the nine after it
const BAND: u16 = 0x110;
/// And what the buttons do
const DUTY: u16 = 0x120;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    values: [i32; RULES.len()],
    pub lid_stops: i32,
    pub music_ms: u32,
    pub announced: bool,
    /// Half decibels, -24 to 24
    pub gains: [i8; BANDS],
    /// See `ft_view::model::Model::duties`
    pub duties: [u8; BUTTONS],
    unknown: Vec<(u16, i32)>,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            values: RULES.map(|r| r.3),
            lid_stops: 0,
            music_ms: 0,
            announced: false,
            gains: [0; BANDS],
            duties: [0; BUTTONS],
            unknown: Vec::new(),
        }
    }
}
impl Settings {
    pub fn get(&self, s: Setting) -> i32 {
        self.values[s as usize]
    }
    /// A value out of range changes nothing.
    pub fn set(&mut self, s: Setting, v: i32) {
        let (_, low, high, _) = RULES[s as usize];
        if (low..=high).contains(&v) {
            self.values[s as usize] = v;
        }
    }
    fn write(&self, w: &mut Wr) {
        let own = RULES.iter().map(|r| (r.0 as u16, self.get(r.0)));
        let bands = (BAND..).zip(self.gains.map(i32::from));
        let duties = (DUTY..).zip(self.duties.map(i32::from));
        let listened = (self.music_ms > 0).then_some((LISTENING, self.music_ms as i32));
        let seen = self.announced.then_some((ANNOUNCED, 1));
        for (n, v) in own
            .chain([(LID_STOPS, self.lid_stops)])
            .chain(listened)
            .chain(seen)
            .chain(bands)
            .chain(duties)
            .chain(self.unknown.iter().copied())
        {
            w.u16(n).i32(v);
        }
    }
    fn read(data: &[u8]) -> Settings {
        let mut s = Settings::default();
        let mut r = Rd::new(data);
        while let (Ok(n), Ok(v)) = (r.u16le(), r.i32le()) {
            match RULES.get(n as usize) {
                Some(rule) => s.set(rule.0, v),
                None if n == LID_STOPS => s.lid_stops = v.max(0),
                None if n == LISTENING => s.music_ms = v.clamp(0, crate::encore::GOAL as i32) as u32,
                None if n == ANNOUNCED => s.announced = v == 1,
                None if (BAND..BAND + BANDS as u16).contains(&n) => {
                    s.gains[(n - BAND) as usize] = v.clamp(-24, 24) as i8
                }
                // a duty of a later version is none here
                None if (DUTY..DUTY + BUTTONS as u16).contains(&n) => {
                    s.duties[(n - DUTY) as usize] = if (0..DUTIES as i32).contains(&v) { v as u8 } else { 0 }
                }
                None => s.unknown.push((n, v)),
            }
        }
        s
    }
}

/// The song of the last session, as far as it is needed without the library.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Last {
    /// What the engine opens, see `ft_library::Song::source`. `mark` is that of the song, for a file may hold several:
    /// `part` is the piece of this one.
    pub path: String,
    pub mark: u64,
    pub part: Option<(u32, Option<u32>)>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub format: String,
    pub ms: u32,
    pub len_ms: u32,
    pub gain: f32,
    /// See `cost`
    pub kbps: u32,
    pub cost: u8,
    pub cover: Place,
    pub lyrics: Place,
}
impl Last {
    fn write(&self, w: &mut Wr) {
        for s in [&self.path, &self.title, &self.artist, &self.album, &self.format] {
            w.str(cut(s));
        }
        w.u32(self.ms).u32(self.len_ms).u32(self.gain.to_bits()).u32(self.kbps).u8(self.cost);
        for p in [self.cover, self.lyrics] {
            w.u64(p.at).u32(p.len).u8(p.kind as u8);
        }
        let (from, to) = self.part.unwrap_or_default();
        w.u64(self.mark).u8(self.part.is_some() as u8).u32(from).u32(to.unwrap_or(0));
    }
    fn read(data: &[u8]) -> Res<Last> {
        let r = &mut Rd::new(data);
        let place = |r: &mut Rd| -> Res<Place> {
            let (at, len) = (r.u64le()?, r.u32le()?);
            let kind = match r.u8()? {
                0 => Wrapping::Plain,
                1 => Wrapping::Unsync,
                2 => Wrapping::OggBase64,
                3 => Wrapping::Id3Text,
                4 => Wrapping::Ogg,
                6 => Wrapping::Deflate,
                7 => Wrapping::Member,
                _ => return Err(Error::Bad("kind of a place")),
            };
            Ok(Place { at, len, kind })
        };
        let l = Last {
            path: r.str()?,
            title: r.str()?,
            artist: r.str()?,
            album: r.str()?,
            format: r.str()?,
            ms: r.u32le()?,
            len_ms: r.u32le()?,
            gain: f32::from_bits(r.u32le()?),
            kbps: r.u32le()?,
            cost: r.u8()?,
            cover: place(r)?,
            lyrics: place(r)?,
            mark: r.u64le()?,
            part: match (r.u8()?, r.u32le()?, r.u32le()?) {
                (0, ..) => None,
                (_, from, to) => Some((from, Some(to).filter(|&to| to > 0))),
            },
        };
        if !l.path.starts_with('/') || !(0.0..=8.0).contains(&l.gain) {
            return Err(Error::Bad("last song"));
        }
        Ok(l)
    }
}
/// Not longer than `TEXT` bytes, whole letters
fn cut(s: &str) -> &str {
    let mut n = s.len().min(TEXT);
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    &s[..n]
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub settings: Settings,
    pub last: Option<Last>,
    /// `ft_play::Player::save`
    pub queue: Vec<u8>,
    /// `ft_view::View::save`
    pub place: Vec<u8>,
    /// `clock::Clocks::write`
    pub clocks: Vec<u8>,
    unknown: Vec<(u8, Vec<u8>)>,
}
impl State {
    pub fn write(&self) -> Vec<u8> {
        let mut out = Wr::new();
        let mut piece = |name, w: &[u8]| _ = out.u8(name).u32(w.len() as u32).bytes(w);
        let mut w = Wr::new();
        self.settings.write(&mut w);
        piece(SETTINGS, &w.data);
        if let Some(l) = &self.last {
            let mut w = Wr::new();
            l.write(&mut w);
            piece(SONG, &w.data);
        }
        piece(QUEUE, &self.queue);
        piece(PLACE, &self.place);
        piece(CLOCKS, &self.clocks);
        for (name, data) in &self.unknown {
            piece(*name, data);
        }
        out.data
    }
    pub fn read(data: &[u8]) -> State {
        let mut s = State::default();
        let mut r = Rd::new(data);
        while let (Ok(name), Ok(len)) = (r.u8(), r.u32le()) {
            let Ok(piece) = r.take(len as usize) else { break };
            match name {
                SETTINGS => s.settings = Settings::read(piece),
                SONG => s.last = Last::read(piece).ok(),
                QUEUE => s.queue = piece.into(),
                PLACE => s.place = piece.into(),
                CLOCKS => s.clocks = piece.into(),
                _ => s.unknown.push((name, piece.into())),
            }
        }
        s
    }
    /// The last session, or a first one, and the place where the next state goes.
    pub fn load(card: &dyn Files) -> (State, Slots) {
        let mut slots = Slots::new(&alloc::format!("{HOME}/state"), KIND, LIMIT);
        let old = (0..=DOUBTS).find_map(|_| match slots.load(card) {
            Err(Error::Io(_) | Error::NoMemory) => None,
            answer => Some(answer.ok()),
        });
        let state = old.flatten().map(|d| State::read(&d)).unwrap_or_default();
        (state, slots)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::{Mem, Rng};

    fn some() -> State {
        let mut settings = Settings::default();
        settings.set(Setting::Theme, 1);
        settings.lid_stops = 2;
        settings.music_ms = crate::encore::GOAL;
        settings.announced = true;
        settings.gains = [-24, 24, 1, 0, 0, 0, 0, 0, 0, -1];
        settings.duties[3] = DUTIES - 1;
        settings.duties[BUTTONS - 1] = 1;
        settings.unknown.push((77, -5));
        let last = Last {
            path: "/음악/가.mp3*2".into(),
            part: Some((750, None)),
            title: "가".into(),
            ms: 61_000,
            gain: 0.5,
            cover: Place { at: 1 << 33, len: 9, kind: Wrapping::Ogg },
            ..Last::default()
        };
        let unknown = alloc::vec![(99, alloc::vec![1, 2, 3])];
        State {
            settings,
            last: Some(last),
            queue: alloc::vec![7; 300],
            place: alloc::vec![8; 30],
            clocks: alloc::vec![9; 18],
            unknown,
        }
    }
    /// The newer one of the two files gives no answer for a while.
    #[test]
    fn a_card_that_is_silent_for_a_moment() {
        use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
        let m = Mem::new();
        ["/3ds", HOME].iter().for_each(|d| m.make_dir(d).unwrap());
        let mut slots = State::load(&m).1;
        [State::default(), some()].iter().for_each(|s| slots.save(&m, &s.write()).unwrap());
        for (times, newer) in [(1, true), (2, true), (99, false)] {
            let left = AtomicU32::new(times);
            let silent = |_: &str, p: &str| p.ends_with("state.b") && left.fetch_sub(1, Relaxed) as i32 > 0;
            let got = State::load(&ft_base::Moody { card: &m, fails: silent }).0;
            assert_eq!(got == some(), newer, "{times}");
        }
    }
    #[test]
    fn comes_back_with_what_it_does_not_know() {
        assert_eq!(State::read(&some().write()), some());
    }
    #[test]
    fn rules_are_in_the_order_of_the_settings() {
        for (i, (s, low, high, first)) in RULES.into_iter().enumerate() {
            assert_eq!(s as usize, i);
            assert!((low..=high).contains(&first));
        }
    }
    #[test]
    fn water_clock_and_upper_cover_survive_a_state_round_trip() {
        let mut s = some();
        s.settings.set(Setting::Saver, 7);
        s.settings.set(Setting::Upper, 1);
        let saved = s.write();
        let reloaded = State::read(&saved);
        assert_eq!(reloaded.settings.get(Setting::Saver), 7);
        assert_eq!(reloaded.settings.get(Setting::Upper), 1);
    }
    #[test]
    fn the_old_headphone_rule_is_the_default_on_existing_cards() {
        let mut old = Wr::new();
        old.u16(20).i32(1).u16(ANNOUNCED).i32(1).u16(77).i32(-5);
        let mut settings = Settings::read(&old.data);
        assert_eq!(settings.get(Setting::Wide), 1);
        assert_eq!(Setting::PauseOnUnplug as u16, 21);
        assert_eq!(settings.get(Setting::PauseOnUnplug), 1);
        assert_eq!(Setting::HeadsetRemote as u16, 22);
        assert_eq!(settings.get(Setting::HeadsetRemote), 0);
        assert!(settings.announced);
        assert_eq!(settings.unknown, [(77, -5)]);
        settings.set(Setting::PauseOnUnplug, 0);
        settings.set(Setting::HeadsetRemote, 1);
        let mut saved = Wr::new();
        settings.write(&mut saved);
        assert_eq!(Settings::read(&saved.data), settings);
        let mut invalid = Wr::new();
        invalid.u16(21).i32(-1).u16(22).i32(2);
        assert_eq!(Settings::read(&invalid.data).get(Setting::PauseOnUnplug), 1);
        assert_eq!(Settings::read(&invalid.data).get(Setting::HeadsetRemote), 0);
    }
    #[test]
    fn the_own_equalizer_is_behind_the_presets() {
        assert_eq!(OWN as usize, ft_dsp::eq::PRESETS.len());
    }
    #[test]
    fn values_out_of_range_are_not_taken() {
        let mut s = Settings::default();
        s.set(Setting::Depth, 5);
        s.set(Setting::Depth, -1);
        assert_eq!(s, Settings::default());
        let mut w = Wr::new();
        w.u16(Setting::Theme as u16).i32(1000).u16(Setting::Letters as u16).i32(1);
        let s = Settings::read(&w.data);
        assert_eq!((s.get(Setting::Theme), s.get(Setting::Letters)), (0, 1));
    }
    #[test]
    fn long_names_are_cut_between_letters() {
        let long: String = core::iter::repeat_n('가', 5_000).collect();
        let s = State { last: Some(Last { path: "/a".into(), title: long, ..Last::default() }), ..State::default() };
        let title = State::read(&s.write()).last.unwrap().title;
        assert_eq!(title.chars().count(), TEXT / 3);
    }
    #[test]
    fn damage_is_no_disaster() {
        let good = some().write();
        let mut rng = Rng::new(1);
        for _ in 0..20_000 {
            let mut bad = good.clone();
            for _ in 0..1 + rng.below(4) {
                let i = rng.below(bad.len() as u32) as usize;
                bad[i] = rng.next() as u8;
            }
            bad.truncate(rng.below(bad.len() as u32 + 1) as usize);
            State::read(&bad);
        }
    }
    #[test]
    fn a_first_start_has_the_first_values() {
        let (s, _) = State::load(&Mem::new());
        assert_eq!(s, State::default());
        assert_eq!(s.settings.get(Setting::Dim), 60);
    }
}
