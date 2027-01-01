// SPDX-License-Identifier: MIT
//! What stands in the sheets and in the settings: names, present values, what is chosen. No places, no behaviour.
use crate::{
    model::{Model, Playing, Setting, Shelf},
    screens::duty,
    words::{self, Words},
};
use alloc::{format, string::String, vec, vec::Vec};
use ft_text::tongue;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Which shelf
    Shelves,
    Menu,
    Jacket,
    Sleep,
    Eq,
    Upper,
    Theme,
    Language,
    Saver,
    Guise,
    /// What one button does
    Duty,
    /// The values of a setting that have no room beside its name in this language
    Values,
    Info,
}
/// One line of a sheet
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub name: &'static str,
    /// At the right end
    pub value: String,
    pub on: bool,
    pub off: bool,
    /// Of a theme or a language: its number in the settings
    pub number: i32,
}
/// Minutes until the music stops by itself
pub const SLEEPS: [u16; 4] = [15, 30, 60, 90];
/// The most that the hand can pour into the water clock
pub const MOST: u16 = 90;
/// Lines of the menu of the play page
pub const TO_ALBUM: u8 = 0;
pub const AB: u8 = 1;
pub const SLEEP: u8 = 2;
pub const EQ: u8 = 3;
pub const UPPER: u8 = 4;
pub const TIMING: u8 = 5;
pub const NOTE: u8 = 6;
pub const INFO: u8 = 7;
pub const JACKET: u8 = 8;

/// The kinds of shelves in the order of `Words::kinds`
pub const SHELVES: [Shelf; 8] = [
    Shelf::Albums,
    Shelf::Songs,
    Shelf::Artists,
    Shelf::Genres,
    Shelf::Folder(0),
    Shelf::Lists,
    Shelf::Stars,
    Shelf::Recent,
];
/// The place of a shelf in there
pub fn shelf_kind(s: Shelf) -> usize {
    match s {
        Shelf::Albums | Shelf::Album(_) => 0,
        Shelf::Artists | Shelf::Artist(_) => 2,
        Shelf::Genres | Shelf::Genre(_) => 3,
        Shelf::Folder(_) => 4,
        Shelf::Lists | Shelf::List(_) => 5,
        Shelf::Stars => 6,
        Shelf::Recent => 7,
        _ => 1,
    }
}
pub fn eq_name(eq: i32, w: &Words) -> &'static str {
    w.eqs[(eq.max(0) as usize).min(w.eqs.len() - 1)]
}

/// The languages call themselves by their own names, so that whoever got into a wrong one finds the way back.
fn language(n: i32, w: &Words) -> &'static str {
    let own = usize::try_from(n - 1).ok().and_then(|i| tongue::ALL.get(i));
    own.map_or(w.system, |t| t.name)
}

pub fn choices(kind: Kind, m: &dyn Model, w: &'static Words, shelf: Shelf) -> Vec<Choice> {
    let one_of = |names: &[&'static str], now: usize| -> Vec<Choice> {
        names.iter().enumerate().map(|(i, name)| Choice { name, on: i == now, ..Choice::default() }).collect()
    };
    let s = m.status();
    match kind {
        Kind::Shelves => one_of(&w.kinds, shelf_kind(shelf)),
        Kind::Eq => one_of(&w.eqs, m.setting(Setting::Eq).max(0) as usize),
        Kind::Upper => {
            let [scene, cover, spectrum] = w.uppers;
            let history = w.tr("스펙트로그램", "Spectrogram");
            let mut all =
                one_of(&[scene, cover, spectrum, history, w.lyrics], m.setting(Setting::Upper).clamp(0, 3) as usize);
            all[4].off = m.lyrics().is_none() && m.graphics().is_none();
            all
        }
        Kind::Saver => one_of(&w.savers, m.setting(Setting::Saver).max(0) as usize),
        Kind::Guise => one_of(&w.guises, m.setting(Setting::Guise).max(0) as usize),
        Kind::Sleep => {
            // the minutes that are left belong to the choice they came from
            let of = |left: u16| SLEEPS.iter().position(|&s| left <= s).unwrap_or(SLEEPS.len() - 1) + 1;
            let now = s.sleep.map_or(if s.after_song { SLEEPS.len() + 1 } else { 0 }, of);
            let mut names = vec![w.off];
            names.extend(w.sleeps);
            names.push(w.after_song);
            one_of(&names, now)
        }
        Kind::Menu => {
            let now = m.now();
            let time = |ms: u32| words::time(ms);
            let ab = match now.ab {
                (Some(a), Some(b)) => format!("{}–{}", &*time(a), &*time(b)),
                (Some(a), None) => format!("{}–", &*time(a)),
                _ => w.off.into(),
            };
            let sleep = match s.sleep {
                Some(min) => w.minutes(min),
                None => if s.after_song { w.after_song } else { w.off }.into(),
            };
            let off = now.state == Playing::Nothing;
            let line = |name, value, off| Choice { name, value, off, ..Choice::default() };
            vec![
                line(w.to_album, String::new(), off || now.album.is_none()),
                line(w.ab, ab, off),
                line(w.sleep, sleep, false),
                line(w.eq, eq_name(m.setting(Setting::Eq), w).into(), false),
                line(
                    w.upper,
                    match m.setting(Setting::Upper) {
                        3 => w.tr("스펙트로그램", "Spectrogram"),
                        n => w.uppers[n.clamp(0, 2) as usize],
                    }
                    .into(),
                    false,
                ),
                line(w.timing, String::new(), off),
                line(w.note, m.slips().map_or(String::new(), |s| format!("{}", w.count(s.list.len() as u32))), off),
                line(w.info, String::new(), off),
                line(w.uppers[1], String::new(), off || m.jacket(false).is_none()),
            ]
        }
        Kind::Jacket => {
            let row = |album, reset| {
                let name = if album {
                    w.tr("앨범 표지", "Cover of the album")
                } else {
                    w.tr("곡 표지", "Cover of the song")
                };
                let value = if reset { w.tr("자동", "Auto") } else { w.tr("사진", "Photos") };
                let off = m.jacket(album).is_none_or(|(_, set)| reset && !set);
                Choice { name, value: value.into(), off, ..Choice::default() }
            };
            vec![row(false, false), row(true, false), row(false, true), row(true, true)]
        }
        Kind::Language => {
            let now = m.setting(Setting::Language);
            let one = |&n: &u8| Choice {
                name: language(n as i32, w),
                on: n as i32 == now,
                number: n as i32,
                ..Choice::default()
            };
            [0].iter().chain(m.languages()).map(one).collect()
        }
        Kind::Info | Kind::Theme | Kind::Duty | Kind::Values => Vec::new(),
    }
}
/// The values of a setting that has them in its line
pub fn values(s: Setting, m: &dyn Model, w: &'static Words) -> Vec<Choice> {
    let now = m.setting(s);
    let picked = (0..PARTS).flat_map(|part| lines(part, m, w, "")).find_map(|line| match line {
        Line::Pick(of, _, names, values) if of == s => Some((names, values)),
        _ => None,
    });
    let one = |(name, number)| Choice { name, on: number == now, number, ..Choice::default() };
    picked.map_or(Vec::new(), |(names, values)| names.into_iter().zip(values).map(one).collect())
}
/// The themes that are offered, with their numbers
pub fn themes(all: Vec<(i32, [&'static str; 2])>, m: &dyn Model, w: &Words) -> Vec<Choice> {
    let now = m.setting(Setting::Theme);
    let one =
        |(i, n): (i32, [&'static str; 2])| Choice { name: w.either(n), on: i == now, number: i, ..Choice::default() };
    all.into_iter().map(one).collect()
}
/// One line of the details of a song
#[derive(Clone, Debug, PartialEq)]
pub struct Fact {
    pub name: &'static str,
    pub value: String,
    /// Where it leads when it is touched
    pub to: Option<To>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    /// The song in this list
    Shelf(Shelf),
    /// The file can get another name.
    File,
}
/// What is known about the song that plays
pub fn facts(m: &dyn Model, w: &Words) -> Vec<Fact> {
    let now = m.now();
    let i = m.info(now.id);
    let number = |n: u16| if n == 0 { String::new() } else { format!("{n}") };
    let time = String::from(&*words::length(now.len_ms));
    let [artist, album, folder] = m.homes(now.id).map(|s| s.map(To::Shelf));
    let all = [
        (w.title, i.title.into(), None),
        (w.artist, i.artist.into(), artist),
        (w.album, i.album.into(), album),
        (w.track, number(i.track), None),
        (w.year, number(i.year), None),
        (w.length, time, None),
        (w.format, i.format.into(), None),
        (w.folder, i.folder.into(), folder),
        (w.file, i.file.into(), m.movable(now.id).map(|_| To::File)),
    ];
    all.into_iter().filter(|f| !f.1.is_empty()).map(|(name, value, to)| Fact { name, value, to }).collect()
}

/// One line of the settings
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// Name, values side by side, and what each stands for
    Pick(Setting, &'static str, Vec<&'static str>, Vec<i32>),
    /// The same when the values have no room beside the name: only the present one, and it opens a sheet
    Few(Setting, &'static str, &'static str),
    /// The value opens a sheet
    Open(Kind, &'static str, &'static str),
    /// A button of the console and what it does on the play page; opens a sheet, too
    Button(u8, &'static str, &'static str),
    Rescan(&'static str),
    /// The leaflets of the toys are shown once more
    Again(&'static str, &'static str),
    Credit(&'static str, &'static str, Option<u8>),
    Fact(&'static str, String),
}
/// The groups of the settings that have something to choose
const PARTS: u8 = 3;
/// The lines of one of the four groups
pub fn lines(part: u8, m: &dyn Model, w: &'static Words, theme: &'static str) -> Vec<Line> {
    let pick =
        |s, name, values: &[&'static str]| Line::Pick(s, name, values.into(), (0..values.len() as i32).collect());
    let switch = [w.off, w.on];
    match part {
        0 => {
            let mut lines = vec![
                Line::Open(Kind::Theme, w.theme, theme),
                Line::Open(Kind::Language, w.language, language(m.setting(Setting::Language), w)),
                pick(Setting::Letters, w.letters, &w.sizes),
                pick(Setting::Depth, w.depth, &[w.off, "1", "2", "3", "4"]),
                pick(Setting::Tilt, w.tilt, &switch),
                pick(Setting::Motion, w.motion, &switch),
                Line::Pick(Setting::Dim, w.dim, w.dims.into(), vec![0, 30, 60, 180]),
                Line::Open(
                    Kind::Saver,
                    w.saver,
                    w.savers[(m.setting(Setting::Saver).max(0) as usize).min(w.savers.len() - 1)],
                ),
                pick(Setting::Notes, w.notes, &w.unfolds),
                pick(Setting::Opening, w.opening, &w.openings),
                Line::Again(w.leaflets, w.once_more),
            ];
            if m.status().wide {
                lines.push(pick(Setting::Wide, w.upper, &["400", "800"]));
            }
            lines
        }
        1 => {
            let mut v = vec![
                Line::Pick(Setting::Clicks, w.clicks, w.click.into(), vec![0, 3, 1, 2]),
                Line::Open(Kind::Eq, w.eq, eq_name(m.setting(Setting::Eq), w)),
                Line::Open(Kind::Guise, w.guise, w.guises[m.setting(Setting::Guise).clamp(0, 4) as usize]),
                pick(Setting::Level, w.level, &w.levels),
                pick(Setting::Output, w.output, &w.outputs),
            ];
            let music = m.credits();
            let stop = w.tr("정지", "Stop");
            let random = if music.random && music.playing.is_some() { stop } else { w.tr("무작위", "Random") };
            v.push(Line::Credit(w.tr("크레딧 룸", "Credits Room"), random, None));
            if music.unlocked {
                let mut pressing = |name, n| {
                    let active = music.playing == Some(n) && !music.random;
                    v.push(Line::Credit(name, if active { stop } else { w.play }, Some(n)));
                };
                pressing(w.tr("E  특별 합주", "E  All together"), 4);
                pressing(w.tr("A  전자피아노", "A  Electric piano"), 0);
                pressing(w.tr("B  기타와 첼로", "B  Guitar & cello"), 1);
                pressing(w.tr("C  클라리넷", "C  Clarinet"), 2);
                pressing(w.tr("D  신스와 칩", "D  Synth & chip"), 3);
                pressing(w.tr("F  오르골 독주", "F  Music box solo"), 5);
            }
            if music.playing.is_some() {
                v.extend(closing_lines(w));
            }
            v
        }
        2 => {
            let mut v = vec![
                pick(Setting::LeftHand, w.hand, &w.hands),
                pick(Setting::LidKeys, w.lid_keys, &switch),
                pick(Setting::AutoPlay, w.auto_play, &switch),
                pick(Setting::PauseOnUnplug, w.pause_on_unplug, &switch),
                pick(Setting::HeadsetRemote, w.headset_remote, &switch),
            ];
            v.extend(
                duty::there(m)
                    .map(|b| Line::Button(b as u8, w.buttons[b], duty::name(w, duty::duty(m, b as u8) as u8))),
            );
            v
        }
        _ => {
            let s = m.status();
            let count = |n| format!("{}", w.count(n));
            let mut v = vec![match s.scan {
                Some(scan) => Line::Fact(w.reading, words::so_far(scan, w)),
                None => Line::Rescan(w.rescan),
            }];
            v.push(Line::Fact(w.on_card, count(m.rows(Shelf::Songs))));
            if s.left_out > 0 {
                v.push(Line::Fact(w.left_out, count(s.left_out)));
                v.extend(m.left_out().iter().map(|(why, n)| Line::Fact("", format!("{why} {n}"))));
            }
            v.push(Line::Fact(w.version, env!("CARGO_PKG_VERSION").into()));
            v.push(Line::Fact(w.notices, "Fliptune · GPL-3.0-only".into()));
            for &(ko, en) in CREDITS {
                v.push(Line::Fact("", w.either([ko, en]).into()));
            }
            v.extend(closing_lines(w));
            v
        }
    }
}

fn closing_lines(w: &Words) -> [Line; 2] {
    [
        Line::Fact("", w.tr("들어 주셔서 감사합니다.", "Thank you for listening.").into()),
        Line::Fact("", w.tr("앞으로도 계속 들어주세요:)", "Keep listening :)").into()),
    ]
}

const fn both(text: &'static str) -> (&'static str, &'static str) {
    (text, text)
}

// One value per row. The archive carries the full terms and attribution.
const CREDITS: &[(&str, &str)] = &[
    ("© 2026 Fliptune 기여자", "© 2026 Fliptune team"),
    ("보증 없음 · GPL 재배포", "No warranty · GPL reuse"),
    ("배포본의 고지와 이용 조건", "Terms in the archive"),
    both("LICENSE · NOTICES.md"),
    ("닌텐도와 무관합니다", "Independent of Nintendo"),
    ("글쇠 소리 · 편집 및 혼합", "Key sounds · remixed"),
    both("Mechvibes · Hai Nguyen"),
    both("CC BY 4.0"),
    both("https://mechvibes.com"),
    both("Freesound · CC0"),
    ("옛 책 · 퍼블릭 도메인", "Old book · Public domain"),
    ("오르골 · 옛 가락과 창작곡", "Music box · PD / original"),
    both("FFmpeg · LGPL-2.1+"),
    both("APE · Monkey's Audio"),
    both("Speex, libvpx · BSD"),
    both("IJG · JPEG / musl · MIT"),
    both("MIPS · BSD / Boost · 1.0"),
    both("lazyusf2 · GPL-2.0+"),
    both("kode54 · Mupen64Plus"),
    both("Game_Music_Emu"),
    both("Shay Green · LGPL-2.1+"),
    both("SAP · ASAP spec"),
    both("ASAP 8.0.1 · GPL-2+"),
    both("Highly Theoretical"),
    both("C68K · GPL-2+"),
    both("Z80 · MIT"),
    both("QSound HLE · BSD-3"),
    both("liblc3 · Apache-2.0"),
    both("WavPack · BSD-3"),
    both("libxaac · Apache-2.0"),
    both("libmpegh · Ittiam"),
    both("Opus, opusfile · BSD-3"),
    both("OpenDSP · BSD-2"),
    both("Mbed TLS · Apache-2.0"),
    both("Tremor, libogg · BSD-3"),
    both("minimp3 · CC0"),
    both("libxmp · MIT"),
    both("AdPlug · LGPL-2.1+"),
    both("emu68 · GPL-3+"),
    both("libtfmxaudiodecoder"),
    both("M. Schwendt · GPL-2+"),
    both("ayfly · GPL-2+"),
    both("HivelyTracker · BSD-3"),
    both("Pete Gordon · AHX/HVL"),
    both("IT unpacker · PD"),
    both("OpenMPT · BSD-3"),
    both("MilkyTracker · BSD-3"),
    both("ymfm · BSD-3"),
    both("Aaron Giles · FM tables"),
    both("Fliptune · S98, MDX"),
    both("jsSID · WTFPL"),
    both("MuseScore_General · MIT"),
    both("Fliptune · MUS, XMI"),
    both("Fliptune · KTSS, IDSP"),
    both("vgmstream · format docs"),
    both("Wuffs · MIT"),
    both("dav1d · BSD-2"),
    both("J40 · MIT-0"),
    both("jxl-oxide · MIT"),
    both("OpenJPEG · BSD-2"),
    both("Fliptune, Pocket · MIT"),
    both("libctru, citro3d · zlib"),
    both("zlib · zlib"),
    both("3dsx_crt0 · MPL-2.0"),
    both("newlib · BSD et al."),
    both("libgcc · GPL-3+"),
    both("GCC exception 3.1"),
    both("Rust, libm · MIT"),
    both("compiler_builtins · MIT"),
    both("+ Apache-2.0 with LLVM"),
    both("Unicode · Unicode-3.0"),
    both("Wikidata · CC0"),
    both("Galmuri · OFL-1.1"),
    both("Nanum Pen · OFL-1.1"),
    both("Gowun Batang · OFL-1.1"),
    both("Noto Serif · OFL-1.1"),
    both("Fusion Pixel · OFL-1.1"),
    both("Unifont · OFL-1.1"),
    both("CLDR · Unicode-3.0"),
    both("Noto, Heebo · OFL-1.1"),
    both("Sarabun, Xiaolai · OFL-1.1"),
    both("Playpen Sans · OFL-1.1"),
    both("Mynerve · OFL-1.1"),
    both("Gveret Levin · OFL-1.1"),
    both("Misc Fixed · PD"),
    both("picasso · MIT"),
    both("HYG 4.4 · CC BY-SA 4.0"),
    both("bannertool · MIT"),
    both("makerom · MIT"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        demo::Demo,
        words::{ENGLISH, KOREAN},
    };
    #[test]
    fn present_values_are_chosen() {
        let mut m = Demo::new();
        let on = |c: Vec<Choice>| c.iter().filter(|c| c.on).map(|c| c.name).collect::<Vec<_>>();
        assert_eq!(on(choices(Kind::Shelves, &m, &KOREAN, Shelf::Artist(3))), ["가수"]);
        assert_eq!(on(choices(Kind::Sleep, &m, &KOREAN, Shelf::Albums)), ["끔"]);
        m.status.sleep = Some(31);
        assert_eq!(on(choices(Kind::Sleep, &m, &KOREAN, Shelf::Albums)), ["60분"]);
        assert_eq!(choices(Kind::Menu, &m, &KOREAN, Shelf::Albums)[SLEEP as usize].value, "31분");
        (m.status.sleep, m.status.after_song) = (None, true);
        assert_eq!(on(choices(Kind::Sleep, &m, &ENGLISH, Shelf::Albums)), [ENGLISH.after_song]);
        m.settings[Setting::Eq as usize] = 99;
        assert_eq!(on(choices(Kind::Eq, &m, &ENGLISH, Shelf::Albums)).len(), 0);
        m.ab = (Some(61_000), None);
        assert_eq!(choices(Kind::Menu, &m, &ENGLISH, Shelf::Albums)[AB as usize].value, "1:01–");
        assert!(facts(&m, &KOREAN).iter().all(|f| !f.value.is_empty()));
        let title = Fact { name: KOREAN.title, value: "여름 끝의 버스".into(), to: None };
        assert_eq!(facts(&m, &KOREAN)[0], title);
        // what plays says how long it is, whatever the library thought
        let long = String::from(&*words::time(m.now().len_ms));
        assert!(facts(&m, &KOREAN).contains(&Fact { name: KOREAN.length, value: long, to: None }));
    }
    #[test]
    fn an_empty_card_offers_nothing_for_the_song() {
        let m = Demo::empty();
        let c = choices(Kind::Menu, &m, &KOREAN, Shelf::Albums);
        assert_eq!(
            c.iter().map(|c| c.off).collect::<Vec<_>>(),
            [true, true, false, false, false, true, true, true, true]
        );
    }
}
