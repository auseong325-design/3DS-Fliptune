// SPDX-License-Identifier: MIT
//! CUE positions stay in CD frames until the library knows each file's sample rate.
use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use ft_base::{Error, Res};
use ft_text::charset::{self, Charset};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    pub file: String,
    pub number: u16,
    pub title: String,
    pub performer: String,
    pub start: u32,
    pub end: Option<u32>,
}
impl Track {
    pub fn range(&self, rate: u32) -> (u64, Option<u64>) {
        let samples = |cd: u32| cd as u64 * rate as u64 / 75;
        (samples(self.start), self.end.map(samples))
    }
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Sheet {
    pub title: String,
    pub performer: String,
    /// As in `Info`
    pub genre: String,
    pub tracks: Vec<Track>,
    /// The names of all files, and all tracks, those with data too, as they lie in the image of a disc
    pub files: Vec<String>,
    pub cuts: Vec<Cut>,
}
/// A track in a file of raw sectors
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub file: u16,
    pub number: u16,
    pub audio: bool,
    /// Bytes of a sector
    pub stride: u16,
    /// Where the gap before it begins (index 0), if that is in the same file, and where it begins: bytes
    pub gap: Option<u64>,
    pub start: u64,
}
/// `AUDIO`, `MODE1/2352`
fn stride(mode: &str) -> u16 {
    match mode.rsplit_once('/') {
        Some((_, n)) => n.trim().parse().ok().filter(|n| (2048..=2448).contains(n)).unwrap_or(2352),
        None if mode.eq_ignore_ascii_case("CDG") => 2448,
        None => 2352,
    }
}
fn word(s: &str) -> (&str, &str) {
    let s = s.trim();
    if let Some(q) = s.strip_prefix('"') {
        if let Some((a, b)) = q.split_once('"') {
            return (a, b.trim());
        }
    }
    s.split_once(char::is_whitespace).map_or((s, ""), |(a, b)| (a, b.trim()))
}
fn time(s: &str) -> Res<u32> {
    let mut fields = s.split(':');
    let bad = Error::Bad("CUE time");
    let mut num = || fields.next().and_then(|x| x.parse::<u32>().ok()).ok_or(bad);
    let (m, s, f) = (num()?, num()?, num()?);
    if s >= 60 || f >= 75 || fields.next().is_some() {
        return Err(bad);
    }
    m.checked_mul(4500).and_then(|x| x.checked_add(s * 75 + f)).ok_or(bad)
}
/// Paths are as written. Resolve them against the sheet's directory before opening.
pub fn parse(data: &[u8]) -> Res<Sheet> {
    if data.len() > 256 * 1024 {
        return Err(Error::TooBig);
    }
    let decoded;
    let text = if let Some(b) = data.strip_prefix(&[255, 254]) {
        decoded = charset::decode(b, Charset::Utf16Le);
        &decoded[..]
    } else if let Some(b) = data.strip_prefix(&[254, 255]) {
        decoded = charset::decode(b, Charset::Utf16Be);
        &decoded[..]
    } else if let Ok(v) = core::str::from_utf8(data) {
        v.trim_start_matches('\u{feff}')
    } else {
        decoded = charset::decode(data, charset::guess(data));
        &decoded[..]
    };
    let mut sheet = Sheet::default();
    let mut file = "";
    let mut current: Option<(u16, bool, u16)> = None;
    // the last place in this file that is known: time, byte, bytes of a sector from there on
    let mut known = (0, 0, 2352);
    let mut gap = None;
    let mut title = "";
    let mut artist = "";
    let mut first = true;
    let mut begun = false;
    for line in text.split(['\r', '\n']) {
        if line.len() > 4096 {
            return Err(Error::TooBig);
        }
        let (k, v) = word(line);
        let (a, b) = word(v);
        if k.eq_ignore_ascii_case("FILE") {
            file = if v.starts_with('"') { a } else { v.rsplit_once(char::is_whitespace).map_or(a, |(x, _)| x.trim()) };
            first = true;
            (known, gap) = ((0, 0, 2352), None);
            // a track whose gap lies at the end of the last file has not begun yet
            if begun {
                current = None;
            }
            if sheet.files.len() >= 512 {
                return Err(Error::TooBig);
            }
            sheet.files.push(file.to_string());
        } else if k.eq_ignore_ascii_case("TRACK") {
            let audio = b.eq_ignore_ascii_case("AUDIO") || b.eq_ignore_ascii_case("CDG");
            current = Some((a.parse().map_err(|_| Error::Bad("CUE track"))?, audio, stride(b)));
            (gap, begun) = (None, false);
            title = "";
            artist = "";
        } else if k.eq_ignore_ascii_case("TITLE") || k.eq_ignore_ascii_case("PERFORMER") {
            let value = if v.starts_with('"') { a } else { v };
            match (current.is_some(), k.eq_ignore_ascii_case("TITLE")) {
                (false, true) => sheet.title = value.to_string(),
                (false, false) => sheet.performer = value.to_string(),
                (true, true) => title = value,
                (true, false) => artist = value,
            }
        } else if k.eq_ignore_ascii_case("REM") && a.eq_ignore_ascii_case("GENRE") {
            sheet.genre = crate::field::genres(if b.starts_with('"') { word(b).0 } else { b });
        } else if k.eq_ignore_ascii_case("INDEX") && matches!(a, "00" | "0" | "01" | "1") {
            let Some((number, audio, stride)) = current else { continue };
            let start = time(word(b).0)?;
            if file.is_empty() {
                return Err(Error::Bad("CUE file"));
            }
            let byte = known.1 + start.saturating_sub(known.0) as u64 * known.2 as u64;
            known = (start, byte, stride);
            if a.ends_with('0') {
                gap = Some(byte);
                continue;
            }
            begun = true;
            if sheet.cuts.len() >= 512 {
                return Err(Error::TooBig);
            }
            let file_number = sheet.files.len() as u16 - 1;
            sheet.cuts.push(Cut { file: file_number, number, audio, stride, gap: gap.take(), start: byte });
            if !first {
                if let Some(last) = sheet.tracks.last_mut() {
                    if start <= last.start {
                        return Err(Error::Bad("CUE order"));
                    }
                    last.end = Some(start)
                }
            }
            first = !audio;
            if !audio {
                continue;
            }
            if sheet.tracks.len() >= 512 || file.len() > 1024 || artist.len() > 1024 || title.len() > 1024 {
                return Err(Error::TooBig);
            }
            sheet.tracks.try_reserve(1).map_err(|_| Error::NoMemory)?;
            sheet.tracks.push(Track {
                file: file.to_string(),
                number,
                title: title.to_string(),
                performer: if artist.is_empty() { sheet.performer.clone() } else { artist.to_string() },
                start,
                end: None,
            });
        }
    }
    if sheet.tracks.is_empty() {
        return Err(Error::Bad("CUE audio tracks"));
    }
    Ok(sheet)
}
#[test]
fn multiple() {
    let s = parse(
        br#"PERFORMER "An Artist"
FILE "A B.flac" WAVE
TRACK 01 AUDIO
TITLE "One"
INDEX 01 00:00:00
TRACK 02 AUDIO
INDEX 00 00:01:00
INDEX 01 00:01:01
FILE B.wav WAVE
TRACK 03 AUDIO
PERFORMER Guest
INDEX 01 00:00:00"#,
    )
    .unwrap();
    assert_eq!(s.tracks[0].range(44100), (0, Some(44688)));
    assert_eq!(s.tracks[1].end, None);
    assert_eq!(s.tracks[2].performer, "Guest");
    assert_eq!(s.tracks[0].file, "A B.flac");
    assert!(time("999999999:00:00").is_err());
    assert!(time("00:00:75").is_err())
}

#[test]
fn big5_names() {
    let s=parse(b"FILE \"\xae\xfc\xc3\xe4\xaa\xba\xa8\xae\xaf\xb8.flac\" WAVE\nTRACK 01 AUDIO\nTITLE \"\xc2\xc5\xa4\xd1\xbbP\xa5\xd5\xb6\xb3\"\nINDEX 01 00:00:00\n").unwrap();
    assert_eq!(s.tracks[0].file, "海邊的車站.flac");
    assert_eq!(s.tracks[0].title, "藍天與白雲");
}

#[test]
fn utf16_and_odd_input() {
    let mut data = alloc::vec![255, 254];
    for c in "FILE x.wav WAVE\nTRACK 01 AUDIO\nTITLE \"First\"\nINDEX 01 00:00:02".encode_utf16() {
        data.extend_from_slice(&c.to_le_bytes())
    }
    assert_eq!(parse(&data).unwrap().tracks[0].title, "First");
    for j in 0..data.len() {
        let _ = parse(&data[..j]);
    }
}
