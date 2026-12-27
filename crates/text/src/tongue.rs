// SPDX-License-Identifier: MIT
//! The languages of the screens and what follows from a language alone: its own name, its letters, how it counts and
//! writes numbers. The words themselves are in `lang/`.
//!
//! The place in `ALL` plus one is the number in the settings file: new languages go to the end, none is ever moved.

/// Which letters a language is written with: decides the keyboard and the handwriting
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Script {
    Hangul,
    Latin,
    Kana,
    /// Simplified characters, typed by pinyin
    Hans,
    /// Traditional characters, typed by zhuyin or pinyin
    Hant,
    Cyrillic,
    Greek,
    Georgian,
    Armenian,
    Thai,
    Hebrew,
    Arabic,
}
/// Which form of a noun stands beside a whole number: CLDR 48 cardinal forms for ordinary counts (tools/cldr.mjs). The forms of a language
/// are written in the order in which they are named here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plural {
    /// One form for everything
    None,
    /// 1 | others
    One,
    /// 0 and 1 | others
    ZeroOne,
    /// 1, 21, 31, not 11 | others
    Ending,
    /// 1, 21 | 2 to 4, 22 to 24 | 0, 5 to 20, 25 to 30
    East,
    /// 1 | 2 to 4, 22 to 24 | others
    Polish,
    /// 1 | 2 to 4 | others
    Czech,
    /// 1, 101 | 2, 102 | 3 and 4, 103 and 104 | others
    Slovene,
    /// 1, 21 | 2 to 9, 22 to 29 | 0, 10 to 20, 30
    Lithuanian,
    /// 0, 10 to 20, 30 | 1, 21 | others
    Latvian,
    /// 1 | 0, 2 to 19, 101 to 119 | others
    Romanian,
    /// 1 | 2 | others
    Hebrew,
    /// 0 | 1 | 2 | 3 to 10 | 11 to 99 | 100 to 102
    Arabic,
    /// 1 | 2 | 3 to 6 | 7 to 10 | others
    Irish,
    /// 0 | 1 | 2 | 3 | 6 | others
    Welsh,
    /// What does not end in 4, 6 or 9 | others
    Filipino,
}
impl Plural {
    /// How many forms have to be written
    pub const fn forms(self) -> usize {
        match self {
            Plural::None => 1,
            Plural::One | Plural::ZeroOne | Plural::Ending | Plural::Filipino => 2,
            Plural::East | Plural::Polish | Plural::Czech | Plural::Lithuanian => 3,
            Plural::Latvian | Plural::Romanian | Plural::Hebrew => 3,
            Plural::Slovene => 4,
            Plural::Irish => 5,
            Plural::Arabic | Plural::Welsh => 6,
        }
    }
    /// The form for `n` things
    pub const fn form(self, n: u32) -> usize {
        let (ten, hundred) = (n % 10, n % 100);
        let ends_in_one = ten == 1 && hundred != 11;
        let few = matches!(ten, 2..=4) && !matches!(hundred, 12..=14);
        let teen = matches!(hundred, 11..=19);
        match self {
            Plural::None => 0,
            Plural::One => (n != 1) as usize,
            Plural::ZeroOne => (n > 1) as usize,
            Plural::Ending => !ends_in_one as usize,
            Plural::Filipino => matches!(ten, 4 | 6 | 9) as usize,
            Plural::East if ends_in_one => 0,
            Plural::Polish | Plural::Czech | Plural::Romanian if n == 1 => 0,
            Plural::East | Plural::Polish => 2 - few as usize,
            Plural::Czech => 2 - matches!(n, 2..=4) as usize,
            Plural::Romanian => 2 - (n == 0 || matches!(hundred, 1..=19)) as usize,
            Plural::Slovene => match hundred {
                1 => 0,
                2 => 1,
                3 | 4 => 2,
                _ => 3,
            },
            Plural::Lithuanian if teen || ten == 0 => 2,
            Plural::Lithuanian => (ten != 1) as usize,
            Plural::Latvian if teen || ten == 0 => 0,
            Plural::Latvian => 1 + (ten != 1) as usize,
            Plural::Hebrew => match n {
                1 => 0,
                2 => 1,
                _ => 2,
            },
            Plural::Arabic => match (n, hundred) {
                (0..=2, _) => n as usize,
                (_, 3..=10) => 3,
                (_, 11..=99) => 4,
                _ => 5,
            },
            Plural::Irish => match n {
                1 => 0,
                2 => 1,
                3..=6 => 2,
                7..=10 => 3,
                _ => 4,
            },
            Plural::Welsh => match n {
                0..=3 => n as usize,
                6 => 4,
                _ => 5,
            },
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub struct Tongue {
    /// Name of its file in `lang/` and in the app, as in BCP 47
    pub code: &'static str,
    /// What its speakers call it: this is what the list of languages shows
    pub name: &'static str,
    /// In English, for reports and tools
    pub english: &'static str,
    pub script: Script,
    pub plural: Plural,
    /// Between thousands, and before tenths. The narrow blank is U+202F.
    pub thousands: char,
    pub tenths: char,
    /// From this number on: 1000, or 10,000 where four digits stand together
    pub grouped: u32,
}
impl Tongue {
    /// Written from right to left: rows, tabs and arrows are laid out the other way round
    pub const fn from_right(&self) -> bool {
        matches!(self.script, Script::Hebrew | Script::Arabic)
    }
    /// Its letters reach far below the line or carry signs above and below: two lines close to each other need air between them
    pub fn is_tall(&self) -> bool {
        matches!(self.script, Script::Georgian | Script::Thai | Script::Arabic) || self.code == "vi"
    }
    /// The day on the left of a calendar, 0 for Sunday, for the default region in CLDR 48
    pub fn first_day(&self) -> u8 {
        match self.code {
            "ar" | "fa" => 6,
            "ko" | "en" | "ja" | "zh-Hant" | "pt-BR" | "pt-PT" | "th" | "id" | "fil" | "he" | "af" | "is" => 0,
            _ => 1,
        }
    }
    /// The day of rest and the one beside it, which calendars print in red and in blue. Twice the same where there is only one.
    pub fn rest(&self) -> [u8; 2] {
        match self.code {
            "ar" => [5, 6],
            "fa" => [5, 5],
            "he" => [6, 5],
            _ => [0, 6],
        }
    }
    /// How many days a week has before this one, in the row of a calendar
    pub fn column(&self, day_of_week: u8) -> u8 {
        (day_of_week + 7 - self.first_day()) % 7
    }
    /// The place of a day in a row of seven, from the left: where one reads from the right the first one stands there.
    pub fn place(&self, day_of_week: u8) -> u8 {
        let column = self.column(day_of_week);
        if self.from_right() {
            6 - column
        } else {
            column
        }
    }
    /// The day that has this place, 0 to 6
    pub fn day_at(&self, place: u8) -> u8 {
        (self.first_day() + if self.from_right() { 6 - place } else { place }) % 7
    }
}

const THIN: char = '\u{202F}';
const fn t(
    code: &'static str,
    name: &'static str,
    english: &'static str,
    script: Script,
    plural: Plural,
    (thousands, tenths, grouped): (char, char, u32),
) -> Tongue {
    Tongue { code, name, english, script, plural, thousands, tenths, grouped }
}
// CLDR 48, Latin digits, with narrow spaces for both kinds of non-breaking space
const COMMA: (char, char, u32) = (',', '.', 1000);
const POINT: (char, char, u32) = ('.', ',', 1000);
const BLANK: (char, char, u32) = (THIN, ',', 1000);
const POINT_LATE: (char, char, u32) = ('.', ',', 10_000);
const BLANK_LATE: (char, char, u32) = (THIN, ',', 10_000);

pub const KOREAN: usize = 0;
pub const ENGLISH: usize = 1;
use Plural as P;
use Script::*;
pub static ALL: [Tongue; 58] = [
    t("ko", "한국어", "Korean", Hangul, P::None, COMMA),
    t("en", "English", "English", Latin, P::One, COMMA),
    // The console itself speaks these.
    t("ja", "日本語", "Japanese", Kana, P::None, COMMA),
    t("fr", "Français", "French", Latin, P::ZeroOne, BLANK),
    t("de", "Deutsch", "German", Latin, P::One, POINT),
    t("it", "Italiano", "Italian", Latin, P::One, POINT_LATE),
    t("es", "Español", "Spanish", Latin, P::One, POINT_LATE),
    t("nl", "Nederlands", "Dutch", Latin, P::One, POINT),
    t("pt-PT", "Português (Portugal)", "Portuguese (Portugal)", Latin, P::One, BLANK_LATE),
    t("pt-BR", "Português (Brasil)", "Portuguese (Brazil)", Latin, P::ZeroOne, POINT),
    t("ru", "Русский", "Russian", Cyrillic, P::East, BLANK),
    t("zh-Hans", "简体中文", "Chinese (simplified)", Hans, P::None, COMMA),
    t("zh-Hant", "繁體中文", "Chinese (traditional)", Hant, P::None, COMMA),
    // All letters of these are in the fonts of the player.
    t("sv", "Svenska", "Swedish", Latin, P::One, BLANK),
    t("da", "Dansk", "Danish", Latin, P::One, POINT),
    t("nb", "Norsk bokmål", "Norwegian", Latin, P::One, BLANK),
    t("fi", "Suomi", "Finnish", Latin, P::One, BLANK),
    t("is", "Íslenska", "Icelandic", Latin, P::Ending, POINT),
    t("pl", "Polski", "Polish", Latin, P::Polish, BLANK_LATE),
    t("cs", "Čeština", "Czech", Latin, P::Czech, BLANK),
    t("sk", "Slovenčina", "Slovak", Latin, P::Czech, BLANK),
    t("hu", "Magyar", "Hungarian", Latin, P::One, BLANK_LATE),
    t("ro", "Română", "Romanian", Latin, P::Romanian, POINT),
    t("hr", "Hrvatski", "Croatian", Latin, P::East, POINT),
    t("sl", "Slovenščina", "Slovenian", Latin, P::Slovene, POINT_LATE),
    t("sr", "Српски", "Serbian", Cyrillic, P::East, POINT),
    t("bg", "Български", "Bulgarian", Cyrillic, P::One, BLANK_LATE),
    t("mk", "Македонски", "Macedonian", Cyrillic, P::Ending, POINT),
    t("uk", "Українська", "Ukrainian", Cyrillic, P::East, BLANK),
    t("be", "Беларуская", "Belarusian", Cyrillic, P::East, BLANK_LATE),
    t("el", "Ελληνικά", "Greek", Greek, P::One, POINT),
    t("tr", "Türkçe", "Turkish", Latin, P::One, POINT),
    t("et", "Eesti", "Estonian", Latin, P::One, BLANK_LATE),
    t("lv", "Latviešu", "Latvian", Latin, P::Latvian, BLANK_LATE),
    t("lt", "Lietuvių", "Lithuanian", Latin, P::Lithuanian, BLANK),
    t("sq", "Shqip", "Albanian", Latin, P::One, BLANK_LATE),
    t("ca", "Català", "Catalan", Latin, P::One, POINT),
    t("gl", "Galego", "Galician", Latin, P::One, POINT),
    t("eu", "Euskara", "Basque", Latin, P::One, POINT),
    t("id", "Bahasa Indonesia", "Indonesian", Latin, P::None, POINT),
    t("ms", "Bahasa Melayu", "Malay", Latin, P::None, COMMA),
    t("fil", "Filipino", "Filipino", Latin, P::Filipino, COMMA),
    t("vi", "Tiếng Việt", "Vietnamese", Latin, P::None, POINT),
    t("af", "Afrikaans", "Afrikaans", Latin, P::One, BLANK),
    t("sw", "Kiswahili", "Swahili", Latin, P::One, COMMA),
    t("ga", "Gaeilge", "Irish", Latin, P::Irish, COMMA),
    t("cy", "Cymraeg", "Welsh", Latin, P::Welsh, COMMA),
    t("eo", "Esperanto", "Esperanto", Latin, P::One, BLANK),
    // These need letters of their own; the last three are written from right to left.
    t("kk", "Қазақша", "Kazakh", Cyrillic, P::One, BLANK),
    t("mn", "Монгол", "Mongolian", Cyrillic, P::One, COMMA),
    t("uz", "Oʻzbekcha", "Uzbek", Latin, P::One, BLANK),
    t("az", "Azərbaycanca", "Azerbaijani", Latin, P::One, POINT),
    t("ka", "ქართული", "Georgian", Georgian, P::One, BLANK_LATE),
    t("hy", "Հայերեն", "Armenian", Armenian, P::ZeroOne, BLANK_LATE),
    t("th", "ไทย", "Thai", Thai, P::None, COMMA),
    t("he", "עברית", "Hebrew", Hebrew, P::Hebrew, COMMA),
    t("ar", "العربية", "Arabic", Arabic, P::Arabic, COMMA),
    t("fa", "فارسی", "Persian", Arabic, P::ZeroOne, COMMA),
];

/// The place in `ALL` of the language a console is set to. `language` is CFG_Language, `region` CFG_Region: Portuguese is
/// that of Brazil on consoles sold in America.
pub fn of_console(language: u8, region: u8) -> usize {
    const AMERICA: u8 = 1;
    let code = match language {
        0 => "ja",
        2 => "fr",
        3 => "de",
        4 => "it",
        5 => "es",
        6 => "zh-Hans",
        7 => "ko",
        8 => "nl",
        9 if region == AMERICA => "pt-BR",
        9 => "pt-PT",
        10 => "ru",
        11 => "zh-Hant",
        _ => "en",
    };
    by_code(code).unwrap_or(ENGLISH)
}
pub fn by_code(code: &str) -> Option<usize> {
    ALL.iter().position(|t| t.code == code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, format, string::String, vec::Vec};

    /// The numbers that take each form, as the CLDR writes its samples: `1, 21, 31 | 2-4 | …`
    fn samples(p: Plural) -> String {
        let mut forms: Vec<Vec<u32>> = (0..p.forms()).map(|_| Vec::new()).collect();
        (0..=130).for_each(|n| forms[p.form(n)].push(n));
        let ranges = |v: &Vec<u32>| {
            let mut out: Vec<(u32, u32)> = Vec::new();
            for &n in v {
                match out.last_mut() {
                    Some(r) if r.1 + 1 == n => r.1 = n,
                    _ => out.push((n, n)),
                }
            }
            let few = out.iter().take(4).map(|&(a, b)| if a == b { format!("{a}") } else { format!("{a}-{b}") });
            few.collect::<Vec<_>>().join(", ")
        };
        forms.iter().map(ranges).collect::<Vec<_>>().join(" | ")
    }
    #[test]
    fn a_row_of_days_begins_where_the_language_is_read() {
        for t in &ALL {
            assert!((0..7).all(|d| t.day_at(t.place(d)) == d), "{}", t.code);
            assert_eq!(t.place(t.first_day()), if t.from_right() { 6 } else { 0 }, "{}", t.code);
        }
        assert_eq!(
            ALL.iter().filter(|t| t.from_right()).map(|t| t.code).collect::<BTreeSet<_>>(),
            ["ar", "fa", "he"].into()
        );
    }
    #[test]
    fn counts_as_the_languages_do() {
        for (p, wanted) in [
            (P::None, "0-130"),
            (P::One, "1 | 0, 2-130"),
            (P::ZeroOne, "0-1 | 2-130"),
            (P::Ending, "1, 21, 31, 41 | 0, 2-20, 22-30, 32-40"),
            (P::East, "1, 21, 31, 41 | 2-4, 22-24, 32-34, 42-44 | 0, 5-20, 25-30, 35-40"),
            (P::Polish, "1 | 2-4, 22-24, 32-34, 42-44 | 0, 5-21, 25-31, 35-41"),
            (P::Czech, "1 | 2-4 | 0, 5-130"),
            (P::Slovene, "1, 101 | 2, 102 | 3-4, 103-104 | 0, 5-100, 105-130"),
            (P::Lithuanian, "1, 21, 31, 41 | 2-9, 22-29, 32-39, 42-49 | 0, 10-20, 30, 40"),
            (P::Latvian, "0, 10-20, 30, 40 | 1, 21, 31, 41 | 2-9, 22-29, 32-39, 42-49"),
            (P::Romanian, "1 | 0, 2-19, 101-119 | 20-100, 120-130"),
            (P::Hebrew, "1 | 2 | 0, 3-130"),
            (P::Arabic, "0 | 1 | 2 | 3-10, 103-110 | 11-99, 111-130 | 100-102"),
            (P::Irish, "1 | 2 | 3-6 | 7-10 | 0, 11-130"),
            (P::Welsh, "0 | 1 | 2 | 3 | 6 | 4-5, 7-130"),
            (P::Filipino, "0-3, 5, 7-8, 10-13 | 4, 6, 9, 14"),
        ] {
            assert_eq!(samples(p), wanted, "{p:?}");
        }
    }
    #[test]
    fn every_language_has_a_place_of_its_own() {
        assert_eq!((ALL[KOREAN].code, ALL[ENGLISH].code), ("ko", "en"));
        let codes: BTreeSet<_> = ALL.iter().map(|t| t.code).collect();
        let names: BTreeSet<_> = ALL.iter().map(|t| t.name).collect();
        assert_eq!((codes.len(), names.len()), (ALL.len(), ALL.len()));
        assert_eq!(ALL.iter().filter(|t| t.from_right()).count(), 3);
    }
    #[test]
    fn the_console_picks_its_own_language() {
        let code = |l, r| ALL[of_console(l, r)].code;
        let all: Vec<_> = (0..13).map(|l| code(l, 2)).collect();
        assert_eq!(all, ["ja", "en", "fr", "de", "it", "es", "zh-Hans", "ko", "nl", "pt-PT", "ru", "zh-Hant", "en"]);
        assert_eq!((code(9, 1), code(5, 1)), ("pt-BR", "es"));
    }
    #[test]
    fn a_week_begins_on_its_day() {
        let row = |code: &str| [0, 1, 6].map(|day| ALL[by_code(code).unwrap()].column(day));
        assert_eq!([row("ko"), row("de"), row("fa")], [[0, 1, 6], [6, 0, 5], [1, 2, 0]]);
        let rest = |code: &str| ALL[by_code(code).unwrap()].rest();
        assert_eq!(
            [rest("ko"), rest("de"), rest("he"), rest("ar"), rest("fa")],
            [[0, 6], [0, 6], [6, 5], [5, 6], [5, 5]]
        );
    }
}
