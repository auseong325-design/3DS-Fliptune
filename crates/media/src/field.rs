// SPDX-License-Identifier: MIT
//! What people and programs write into tags, turned into numbers. Shared by all formats.
use crate::Gain;
use alloc::string::{String, ToString};

/// `2011-05-01`, `20110501`, `(C) 1999` → the year. 0 when there is none.
pub fn year(s: &str) -> u16 {
    s.split(|c: char| !c.is_ascii_digit())
        .find(|digits| digits.len() >= 4)
        .and_then(|r| r[..4].parse().ok())
        .filter(|y| (1000..3000).contains(y))
        .unwrap_or(0)
}

/// `3/12` → (3, 12), `03` → (3, 0)
pub fn pair(s: &str) -> (u16, u16) {
    let mut n = s.split('/').map(number);
    (n.next().unwrap_or(0), n.next().unwrap_or(0))
}
/// The number at the beginning. 0 without one, and for more than 9999: nothing is counted that far, so it is something else
pub fn number(s: &str) -> u16 {
    let digits = s.trim_start().bytes().take_while(u8::is_ascii_digit);
    let n = digits.fold(0, |n: u32, d| (10 * n + (d - b'0') as u32).min(10_000));
    if n < 10_000 {
        n as u16
    } else {
        0
    }
}

/// `-6.48 dB` → -648. Nonsense beyond 60 dB counts as not written.
pub fn db(s: &str) -> Option<i16> {
    decimal(s, 2).filter(|v| v.abs() <= 6000).map(|v| v as i16)
}
/// `0.988547` → 32393: full scale is 32768
pub fn peak(s: &str) -> u16 {
    decimal(s, 6).map_or(0, |v| (v.max(0) * 32768 / 1_000_000).min(65535) as u16)
}
/// A number with `places` digits behind the point, as a whole number. A comma is a point too.
fn decimal(s: &str, places: u32) -> Option<i64> {
    let s = s.trim_start();
    let (minus, s) = match s.as_bytes().first()? {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    let (mut v, mut seen, mut behind) = (0i64, false, None);
    for c in s.bytes() {
        match (c, behind) {
            (b'0'..=b'9', Some(n)) if n >= places => {}
            (b'0'..=b'9', _) => {
                v = v.checked_mul(10)?.checked_add((c - b'0') as i64)?;
                seen = true;
                behind = behind.map(|n| n + 1);
            }
            (b'.' | b',', None) => behind = Some(0),
            _ => break,
        }
    }
    let v = v.checked_mul(10i64.pow(places - behind.unwrap_or(0)))?;
    seen.then_some(if minus { -v } else { v })
}

/// Takes `REPLAYGAIN_TRACK_GAIN` and its relatives. The first one written wins. False when the name is another one.
pub fn loudness(g: &mut Gain, key: &str, value: &str) -> bool {
    let is = |k: &str| key.eq_ignore_ascii_case(k);
    // R128 counts in 1/256 dB and aims 5 dB lower than ReplayGain.
    let r128 = || value.trim().parse::<i16>().ok().map(|v| (v as i32 * 100 / 256 + 500) as i16);
    if is("REPLAYGAIN_TRACK_GAIN") {
        g.track = g.track.or_else(|| db(value));
    } else if is("REPLAYGAIN_ALBUM_GAIN") {
        g.album = g.album.or_else(|| db(value));
    } else if is("REPLAYGAIN_TRACK_PEAK") {
        g.track_peak = if g.track_peak == 0 { peak(value) } else { g.track_peak };
    } else if is("REPLAYGAIN_ALBUM_PEAK") {
        g.album_peak = if g.album_peak == 0 { peak(value) } else { g.album_peak };
    } else if is("R128_TRACK_GAIN") {
        g.track = g.track.or_else(r128);
    } else if is("R128_ALBUM_GAIN") {
        g.album = g.album.or_else(r128);
    } else {
        return false;
    }
    true
}

/// `(17)`, `17`, `(17)Rock`, `(RX)`, `((Live)` as ID3 writes them; anything else stays as it is.
pub fn genre(s: &str) -> String {
    let s = s.trim();
    let known = |code: &str| match code {
        "RX" => Some("Remix"),
        "CR" => Some("Cover"),
        _ if code.is_empty() || !code.bytes().all(|b| b.is_ascii_digit()) => None,
        _ => code.parse().ok().and_then(genre_name),
    };
    if let Some(rest) = s.strip_prefix("((") {
        return ["(", rest].concat();
    }
    if let Some((code, rest)) = s.strip_prefix('(').and_then(|r| r.split_once(')')) {
        if let Some(name) = known(code) {
            let rest = rest.trim_start();
            // a name after the code is meant more precisely
            return if rest.is_empty() { name } else { rest }.to_string();
        }
    }
    known(s).unwrap_or(s).to_string()
}

/// All genres of a tag, `; ` between them. Only `;` and a zero divide two of them: `R&B/Soul` and `Hip Hop, Rap` are one.
pub fn genres(s: &str) -> String {
    let mut all = String::new();
    let mut add = |name: String| {
        // that is how programs say that they do not know
        let nothing = ["", "Other", "Unknown", "Unknown Genre"].iter().any(|n| name.eq_ignore_ascii_case(n));
        if !nothing && !all.split("; ").any(|a| a.eq_ignore_ascii_case(&name)) {
            all.push_str(if all.is_empty() { "" } else { "; " });
            all.push_str(&name);
        }
    };
    for mut one in s.split([';', '\0']).map(str::trim) {
        // `(17)(18)` are two
        while let Some(end) = one.find(")(").filter(|_| one.starts_with('(') && !one.starts_with("((")) {
            add(genre(&one[..=end]));
            one = &one[end + 1..];
        }
        add(genre(one));
    }
    all
}

/// The numbers of ID3v1 with Winamp's additions. MP4's `gnre` counts from 1.
pub fn genre_name(n: u8) -> Option<&'static str> {
    GENRES.get(n as usize).copied()
}
#[rustfmt::skip]
static GENRES: [&str; 192] = [
    "Blues", "Classic Rock", "Country", "Dance", "Disco", "Funk", "Grunge", "Hip-Hop", "Jazz", "Metal", "New Age", "Oldies",
    "Other", "Pop", "R&B", "Rap", "Reggae", "Rock", "Techno", "Industrial", "Alternative", "Ska", "Death Metal", "Pranks",
    "Soundtrack", "Euro-Techno", "Ambient", "Trip-Hop", "Vocal", "Jazz+Funk", "Fusion", "Trance", "Classical", "Instrumental",
    "Acid", "House", "Game", "Sound Clip", "Gospel", "Noise", "Alternative Rock", "Bass", "Soul", "Punk", "Space", "Meditative",
    "Instrumental Pop", "Instrumental Rock", "Ethnic", "Gothic", "Darkwave", "Techno-Industrial", "Electronic", "Pop-Folk",
    "Eurodance", "Dream", "Southern Rock", "Comedy", "Cult", "Gangsta", "Top 40", "Christian Rap", "Pop/Funk", "Jungle",
    "Native American", "Cabaret", "New Wave", "Psychedelic", "Rave", "Showtunes", "Trailer", "Lo-Fi", "Tribal", "Acid Punk",
    "Acid Jazz", "Polka", "Retro", "Musical", "Rock & Roll", "Hard Rock", "Folk", "Folk-Rock", "National Folk", "Swing",
    "Fast Fusion", "Bebop", "Latin", "Revival", "Celtic", "Bluegrass", "Avantgarde", "Gothic Rock", "Progressive Rock",
    "Psychedelic Rock", "Symphonic Rock", "Slow Rock", "Big Band", "Chorus", "Easy Listening", "Acoustic", "Humour", "Speech",
    "Chanson", "Opera", "Chamber Music", "Sonata", "Symphony", "Booty Bass", "Primus", "Porn Groove", "Satire", "Slow Jam",
    "Club", "Tango", "Samba", "Folklore", "Ballad", "Power Ballad", "Rhythmic Soul", "Freestyle", "Duet", "Punk Rock",
    "Drum Solo", "A Cappella", "Euro-House", "Dance Hall", "Goa", "Drum & Bass", "Club-House", "Hardcore Techno", "Terror",
    "Indie", "BritPop", "Afro-Punk", "Polsk Punk", "Beat", "Christian Gangsta Rap", "Heavy Metal", "Black Metal", "Crossover",
    "Contemporary Christian", "Christian Rock", "Merengue", "Salsa", "Thrash Metal", "Anime", "J-Pop", "Synthpop", "Abstract",
    "Art Rock", "Baroque", "Bhangra", "Big Beat", "Breakbeat", "Chillout", "Downtempo", "Dub", "EBM", "Eclectic", "Electro",
    "Electroclash", "Emo", "Experimental", "Garage", "Global", "IDM", "Illbient", "Industro-Goth", "Jam Band", "Krautrock",
    "Leftfield", "Lounge", "Math Rock", "New Romantic", "Nu-Breakz", "Post-Punk", "Post-Rock", "Psytrance", "Shoegaze",
    "Space Rock", "Trop Rock", "World Music", "Neoclassical", "Audiobook", "Audio Theatre", "Neue Deutsche Welle", "Podcast",
    "Indie Rock", "G-Funk", "Dubstep", "Garage Rock", "Psybient",
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers() {
        assert_eq!(
            [year("2011-05-01"), year("20110501"), year("(C) 1999"), year("05/01/2011")],
            [2011, 2011, 1999, 2011]
        );
        assert_eq!([year(""), year("99"), year("9999"), year("봄 2020년")], [0, 0, 0, 2020]);
        assert_eq!(
            [pair("3/12"), pair("03"), pair(""), pair("A1"), pair(" 7 / 9 ")],
            [(3, 12), (3, 0), (0, 0), (0, 0), (7, 9)]
        );
        assert_eq!(
            [pair("99999999999/2"), pair("9999"), pair("10000"), pair("0012")],
            [(0, 2), (9999, 0), (0, 0), (12, 0)]
        );
    }
    #[test]
    fn loudness_texts() {
        assert_eq!(
            [db("-6.48 dB"), db("+3.2"), db("0"), db("-6,4800000004 dB")],
            [Some(-648), Some(320), Some(0), Some(-648)]
        );
        assert_eq!([db(""), db("dB"), db("-"), db("999.0"), db("99999999999999999999999")], [None; 5]);
        assert_eq!(
            [peak("1.000000"), peak("0.5"), peak("1.25"), peak("9"), peak("-1"), peak("x")],
            [32768, 16384, 40960, 65535, 0, 0]
        );
        let mut g = Gain::default();
        assert!(loudness(&mut g, "replaygain_track_gain", "-3.10 dB") && loudness(&mut g, "R128_TRACK_GAIN", "0"));
        assert!(loudness(&mut g, "R128_ALBUM_GAIN", "-512") && !loudness(&mut g, "TITLE", "x"));
        assert_eq!((g.track, g.album), (Some(-310), Some(300)));
    }
    #[test]
    fn kinds_of_music() {
        for (s, want) in [
            ("(17)", "Rock"),
            ("17", "Rock"),
            ("(17)Soft Rock", "Soft Rock"),
            ("(RX)", "Remix"),
            ("((Live)", "(Live)"),
            ("(Live)", "(Live)"),
            ("발라드", "발라드"),
            ("191", "Psybient"),
            ("192", "192"),
            ("80s", "80s"),
            ("(", "("),
            ("", ""),
        ] {
            assert_eq!(genre(s), want, "{s}");
        }
        for (s, want) in [
            ("(17)(18)", "Rock; Techno"),
            ("(17)(RX)Slow; Pop\0 pop ", "Rock; Slow; Pop"),
            ("17;12\0R&B/Soul", "Rock; R&B/Soul"),
            ("Hip Hop, Rap", "Hip Hop, Rap"),
            ("(((", "(("),
            (")(", ")("),
            (";;\0", ""),
        ] {
            assert_eq!(genres(s), want, "{s}");
        }
    }
}
