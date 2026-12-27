// SPDX-License-Identifier: MIT
//! Parse on the worker. The player only needs the sorted lines and a binary search.
use crate::charset::{decode, guess, Charset};
use alloc::{borrow::Cow, string::String, vec::Vec};
use core::{
    fmt::Write,
    mem, str,
    sync::atomic::{AtomicU32, Ordering::Relaxed},
};

pub const MAX_BYTES: usize = 512 * 1024;
const MAX_LINES: usize = 4000;
const MAX_CHARS: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Lrc,
    Plain,
    Sylt,
    Uslt,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    pub ms: Option<u32>,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lyrics {
    pub lines: Vec<Line>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub by: Option<String>,
}

/// Goes up when somebody has written the lyrics of a song: whoever shows them reads them again.
pub fn changes() -> u32 {
    CHANGES.load(Relaxed)
}
pub fn changed() {
    CHANGES.fetch_add(1, Relaxed);
}
static CHANGES: AtomicU32 = AtomicU32::new(0);

/// The lines of an LRC file as they stand in it, for somebody who corrects them: also those without a time, blank ones, and marks
/// inside of a line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Raw {
    /// Title, artist and what else is told in front of the words, line by line
    pub head: Vec<String>,
    pub lines: Vec<Line>,
}
impl Raw {
    pub fn read(text: &str) -> Raw {
        let mut raw = Raw::default();
        let mut offset = 0;
        for row in text.lines().map(str::trim) {
            let (mut tags, mut own) = (Lyrics::default(), 0);
            let Some(mut rest) = metadata(row, &mut tags, &mut own) else { continue };
            if !row.is_empty() && rest.is_empty() {
                if own == 0 {
                    raw.head.push(row.into());
                }
                offset = if own == 0 { offset } else { own };
                continue;
            }
            let first = raw.lines.len();
            while let Some((ms, tail)) = stamp(rest, b'[', b']') {
                raw.lines.push(Line { ms: Some(ms), text: String::new() });
                rest = tail.trim_start();
            }
            if first == raw.lines.len() {
                raw.lines.push(Line::default());
            }
            raw.lines[first..].iter_mut().for_each(|l| l.text = rest.into());
        }
        while raw.lines.last().is_some_and(|l| l.ms.is_none() && l.text.is_empty()) {
            raw.lines.pop();
        }
        let early = |t: u32| (i64::from(t) - i64::from(offset)).clamp(0, u32::MAX as i64) as u32;
        raw.lines.iter_mut().for_each(|l| l.ms = l.ms.map(early));
        raw.sort();
        raw
    }
    /// By time. A line without one stays behind the line that it follows.
    pub fn sort(&mut self) {
        let mut last = 0;
        let mut all: Vec<(u32, Line)> = mem::take(&mut self.lines)
            .into_iter()
            .map(|l| {
                last = l.ms.unwrap_or(last);
                (last, l)
            })
            .collect();
        all.sort_by_key(|l| l.0);
        self.lines = all.into_iter().map(|l| l.1).collect();
    }
    pub fn write(&self) -> String {
        let mut out = String::new();
        for h in &self.head {
            out.push_str(h);
            out.push('\n');
        }
        for l in &self.lines {
            if let Some(ms) = l.ms {
                time(&mut out, ms, ['[', ']']);
            }
            out.push_str(&l.text);
            out.push('\n');
        }
        out
    }
}
/// A line gets another time, and the marks for its single words go along with it.
pub fn moved(line: &mut Line, ms: Option<u32>) {
    let old = core::mem::replace(&mut line.ms, ms);
    let marks = |s: &str| s.match_indices('<').find_map(|(i, _)| stamp(&s[i..], b'<', b'>').map(|m| m.0));
    let (Some(to), Some(first)) = (ms, marks(&line.text)) else { return };
    let by = i64::from(to) - i64::from(old.unwrap_or(first));
    let mut out = String::new();
    let mut rest = line.text.as_str();
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if let Some((t, tail)) = stamp(rest, b'<', b'>') {
            time(&mut out, (i64::from(t) + by).clamp(0, u32::MAX as i64) as u32, ['<', '>']);
            rest = tail;
        } else {
            out.push('<');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    line.text = out;
}
fn time(out: &mut String, ms: u32, [open, close]: [char; 2]) {
    let _ = write!(out, "{open}{:02}:{:02}.{:02}{close}", ms / 60_000, ms / 1000 % 60, ms / 10 % 100);
}
/// A line without the marks for single words
pub fn plain(line: &str) -> Cow<'_, str> {
    words(line).unwrap_or(Cow::Borrowed(line))
}

impl Lyrics {
    /// Zero before the first cue, on plain text, or when empty.
    pub fn at(&self, ms: u32) -> usize {
        self.lines.partition_point(|line| line.ms.is_some_and(|t| t <= ms)).saturating_sub(1)
    }
}

/// Timed lines win over untimed text. Equal times share a line in file order.
/// Keeps up to 4,000 entries of 1,000 characters. Rejects inputs above 512 KiB
/// or repeated LRC lines expanding beyond 1.5 MiB of UTF-8.
///
/// LRC and plain text are distinguished by content. For ID3 pass the
/// de-unsynchronised frame body, including the encoding byte. Frame-based
/// SYLT needs `parse_with_frame` and returns no lines without a time base.
pub fn parse(data: &[u8], hint: Kind) -> Lyrics {
    parse_with_frame(data, hint, 0, 0)
}

/// Use the MPEG frame size in samples and the stream's sample rate in Hz.
/// Convert absolute positions once to avoid accumulating rounding errors.
pub fn parse_with_frame(data: &[u8], hint: Kind, samples: u32, hz: u32) -> Lyrics {
    if data.len() > MAX_BYTES {
        return Lyrics::default();
    }
    match hint {
        Kind::Sylt | Kind::Uslt => id3(data, hint, samples, hz),
        Kind::Plain | Kind::Lrc => payload(data),
    }
    .unwrap_or_default()
}

// Accept the value alone or the MP4 item with its nested data box.
fn payload(mut data: &[u8]) -> Option<Lyrics> {
    for name in [b"\xa9lyr", b"data"] {
        if data.starts_with(&[0]) && data.get(4..8) == Some(name) {
            let end = u32::from_be_bytes(*data.first_chunk()?) as usize;
            data = data.get(8..end)?;
            if name == b"data" {
                let encoding = match data.get(..4)? {
                    [0, 0, 0, 1] => Charset::Utf8,
                    [0, 0, 0, 2] => Charset::Utf16Be,
                    _ => return None,
                };
                return text(&decoded(data.get(8..)?, Some(encoding)));
            }
        }
    }
    text(&decoded(data, None))
}

fn bom(data: &[u8]) -> Option<(Charset, &[u8])> {
    match data {
        [0xff, 0xfe, rest @ ..] => Some((Charset::Utf16Le, rest)),
        [0xfe, 0xff, rest @ ..] => Some((Charset::Utf16Be, rest)),
        [0xef, 0xbb, 0xbf, rest @ ..] => Some((Charset::Utf8, rest)),
        _ => None,
    }
}

fn decoded(data: &[u8], encoding: Option<Charset>) -> Cow<'_, str> {
    let (encoding, data) = match bom(data) {
        Some((kind, tail)) => (Some(kind), tail),
        None => (encoding, data),
    };
    let encoding = match (encoding, data) {
        // ASCII punctuation in BOM-less UTF-16 LRC files.
        (None, [0, 1..=127, 0, 1..=127, ..]) => Some(Charset::Utf16Be),
        (None, [1..=127, 0, 1..=127, 0, ..]) => Some(Charset::Utf16Le),
        _ => encoding,
    };
    if matches!(encoding, None | Some(Charset::Utf8)) {
        if let Ok(s) = str::from_utf8(data) {
            return Cow::Borrowed(s.split('\0').next().unwrap_or_default());
        }
    }
    Cow::Owned(decode(data, encoding.unwrap_or_else(|| guess(data))))
}

fn stamp(s: &str, open: u8, close: u8) -> Option<(u32, &str)> {
    let bytes = s.as_bytes();
    if bytes.first() != Some(&open) {
        return None;
    }
    // Bound lookahead even for a whole file of unmatched '<' characters.
    let end = bytes.iter().take(14).position(|&b| b == close)?;
    let (min, rest) = s[1..end].split_once(':')?;
    let sec = rest.get(..2)?;
    if !min.bytes().all(|b| b.is_ascii_digit()) || !sec.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let seconds: u32 = sec.parse().ok()?;
    if seconds >= 60 {
        return None;
    }
    let fraction = match &rest.as_bytes()[2..] {
        [] => 0,
        [b'.' | b':', digits @ ..] if (1..=3).contains(&digits.len()) => {
            let mut value = 0;
            for &digit in digits {
                if !digit.is_ascii_digit() {
                    return None;
                }
                value = value * 10 + u32::from(digit - b'0');
            }
            value * [0, 100, 10, 1][digits.len()]
        }
        _ => return None,
    };
    let time = min.parse::<u32>().ok()?.checked_mul(60_000)?.checked_add(seconds * 1000 + fraction)?;
    Some((time, &s[end + 1..]))
}

fn limited(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((end, _)) => &s[..end],
        None => s,
    }
}

fn copy(s: &str) -> Option<String> {
    let mut out = String::new();
    out.try_reserve_exact(s.len()).ok()?;
    out.push_str(s);
    Some(out)
}

fn words(mut s: &str) -> Option<Cow<'_, str>> {
    if !s.contains('<') {
        return Some(Cow::Borrowed(s));
    }
    let mut out = String::new();
    out.try_reserve_exact(s.len().min(MAX_CHARS * 4)).ok()?;
    let mut left = MAX_CHARS;
    while let Some(ch) = s.chars().next() {
        if let Some((_, rest)) = stamp(s, b'<', b'>') {
            s = rest;
            continue;
        }
        out.push(ch);
        s = &s[ch.len_utf8()..];
        left -= 1;
        if left == 0 {
            break;
        }
    }
    Some(Cow::Owned(out))
}

fn metadata<'a>(mut s: &'a str, out: &mut Lyrics, offset: &mut i32) -> Option<&'a str> {
    while let Some((tag, tail)) = s.strip_prefix('[').and_then(|s| s.split_once(']')) {
        let Some((key, value)) = tag.split_once(':') else { break };
        let value = value.trim();
        if key.eq_ignore_ascii_case("offset") {
            if let Ok(n) = value.parse() {
                *offset = n;
            }
        } else if key.eq_ignore_ascii_case("ti") {
            out.title = Some(copy(limited(value, MAX_CHARS))?);
        } else if key.eq_ignore_ascii_case("ar") {
            out.artist = Some(copy(limited(value, MAX_CHARS))?);
        } else if key.eq_ignore_ascii_case("by") {
            out.by = Some(copy(limited(value, MAX_CHARS))?);
        } else if !["al", "length", "re", "ve"].iter().any(|k| key.eq_ignore_ascii_case(k)) {
            break;
        }
        s = tail.trim_start();
    }
    Some(s)
}

fn text(s: &str) -> Option<Lyrics> {
    let s = s.trim();
    let s = match s.split_once('=') {
        Some((k, v)) if ["lyrics", "syncedlyrics", "©lyr"].iter().any(|name| k.eq_ignore_ascii_case(name)) => {
            v.trim_start_matches('\u{feff}').trim()
        }
        _ => s,
    };
    let rows =
        s.split_terminator('\r').flat_map(|row| row.strip_prefix('\n').unwrap_or(row).split('\n')).map(str::trim);
    let mut timed = false;
    let mut out = Lyrics::default();
    let mut offset = 0;
    // A repeated cue can otherwise expand a short input into megabytes of copies.
    let mut budget = 3 * MAX_BYTES;
    for row in rows {
        let mut rest = metadata(row, &mut out, &mut offset)?;
        if !row.is_empty() && rest.is_empty() {
            continue;
        }
        let mut first = out.lines.len();
        while let Some((ms, tail)) = stamp(rest, b'[', b']') {
            if !timed {
                // Untimed preamble in an otherwise timed file.
                out.lines.clear();
                first = 0;
                timed = true;
            }
            if out.lines.len() < MAX_LINES {
                out.lines.try_reserve(1).ok()?;
                out.lines.push(Line { ms: Some(ms), text: String::new() });
            }
            rest = tail.trim_start();
        }
        if first == out.lines.len() {
            if !timed && first < MAX_LINES {
                out.lines.try_reserve(1).ok()?;
                out.lines.push(Line { ms: None, text: copy(limited(rest, MAX_CHARS))? });
            }
            continue;
        }
        let clean = words(rest)?;
        let phrase = limited(clean.trim(), MAX_CHARS);
        budget = budget.checked_sub(phrase.len() * (out.lines.len() - first))?;
        for line in &mut out.lines[first..] {
            line.text = copy(phrase)?;
        }
    }
    if timed {
        for line in &mut out.lines {
            line.ms = line.ms.map(|t| (i64::from(t) - i64::from(offset)).clamp(0, u32::MAX as i64) as u32);
        }
        group(&mut out.lines)?;
    }
    Some(out)
}

// Four stable byte passes. Usually a file is already in order.
fn group(lines: &mut Vec<Line>) -> Option<()> {
    if !lines.is_sorted_by_key(|l| l.ms) {
        let mut scratch = Vec::new();
        scratch.try_reserve_exact(lines.len()).ok()?;
        scratch.resize_with(lines.len(), Line::default);
        for shift in [0, 8, 16, 24] {
            let key = |line: &Line| ((line.ms.unwrap_or_default() >> shift) & 255) as usize;
            let mut next = [0usize; 256];
            for line in lines.iter() {
                next[key(line)] += 1;
            }
            let mut sum = 0;
            for n in &mut next {
                sum += *n;
                *n = sum - *n;
            }
            for line in lines.iter_mut() {
                let n = &mut next[key(line)];
                scratch[*n] = mem::take(line);
                *n += 1;
            }
            mem::swap(lines, &mut scratch);
        }
    }
    let mut used = 0;
    let mut count = 0;
    for i in 0..lines.len() {
        if used == 0 || lines[used - 1].ms != lines[i].ms {
            count = lines[i].text.chars().count();
            lines.swap(used, i);
            used += 1;
        } else if count + 1 < MAX_CHARS && !lines[i].text.is_empty() {
            let extra = mem::take(&mut lines[i].text);
            let text = &mut lines[used - 1].text;
            text.try_reserve(extra.len() + 1).ok()?;
            if count > 0 {
                text.push('\n');
                count += 1;
            }
            let part = limited(&extra, MAX_CHARS - count);
            text.push_str(part);
            count += part.chars().count();
        }
    }
    lines.truncate(used);
    Some(())
}

// The terminator must be aligned to a code unit, not just a pair of zero bytes.
fn field<'a>(data: &mut &'a [u8], width: usize) -> Option<&'a [u8]> {
    let end = data.chunks_exact(width).position(|unit| unit.iter().all(|&b| b == 0))? * width;
    let value = &data[..end];
    *data = &data[end + width..];
    Some(value)
}

fn id3(data: &[u8], hint: Kind, samples: u32, hz: u32) -> Option<Lyrics> {
    let synced = hint == Kind::Sylt;
    let mut body = data.get(if synced { 6.. } else { 4.. })?;
    let width = match data[0] {
        0 | 3 => 1,
        1 | 2 => 2,
        _ => return None,
    };
    let descriptor = field(&mut body, width)?;
    let mut encoding = match data[0] {
        0 => None, // Often CP949 or Shift-JIS despite the Latin-1 label.
        1 => Some(bom(descriptor).map_or(Charset::Utf16Le, |b| b.0)),
        2 => Some(Charset::Utf16Be),
        _ => Some(Charset::Utf8),
    };
    if !synced {
        return text(&decoded(body, encoding));
    }
    let (scale, divisor) = match data[4] {
        1 if samples > 0 && hz > 0 => (u64::from(samples) * 1000, u64::from(hz)),
        2 => (1, 1),
        _ => return None,
    };
    let events = core::iter::from_fn(move || {
        let bytes = field(&mut body, width)?;
        let (raw, rest) = body.split_first_chunk::<4>()?;
        body = rest;
        Some((bytes, u32::from_be_bytes(*raw)))
    });
    // Some files use one event per line. With explicit breaks the events
    // are syllables instead. Count lines, not syllables, against the limit.
    let syllables = events
        .clone()
        .any(|(s, _)| s.chunks_exact(width).any(|unit| matches!(unit, [10 | 13] | [0, 10 | 13] | [10 | 13, 0])));
    let mut out = Lyrics::default();
    // A single syllable is often ambiguous. Exclude the binary times from the sample.
    if encoding.is_none() {
        let mut sample = Vec::new();
        for (bytes, _) in events.clone() {
            if sample.is_empty() {
                if bytes.is_ascii() {
                    continue;
                }
                sample.try_reserve_exact(4096).ok()?;
            }
            let n = bytes.len().min(4096 - sample.len());
            sample.extend_from_slice(&bytes[..n]);
            if !syllables && sample.len() < 4096 {
                sample.push(b'\n');
            }
            if sample.len() == 4096 {
                break;
            }
        }
        let utf8 = match str::from_utf8(&sample) {
            Ok(_) => true,
            Err(e) => sample.len() == 4096 && e.error_len().is_none(),
        };
        encoding = Some(if utf8 { Charset::Utf8 } else { guess(&sample) });
    }
    let mut remaining = 0;
    let mut start = true;
    'events: for (bytes, t) in events {
        if data[0] == 1 {
            if let Some((order, _)) = bom(bytes) {
                encoding = Some(order);
            }
        }
        let s = decoded(bytes, encoding);
        for (i, part) in s.split(['\n', '\r']).enumerate() {
            start |= i > 0 || !syllables || s.is_empty();
            if part.is_empty() && !s.is_empty() {
                continue;
            }
            if start {
                if out.lines.len() == MAX_LINES {
                    break 'events;
                }
                let ms = u64::from(t).saturating_mul(scale).saturating_add(divisor / 2) / divisor;
                out.lines.try_reserve(1).ok()?;
                out.lines.push(Line { ms: Some(ms.min(u32::MAX as u64) as u32), text: String::new() });
                start = s.is_empty();
                remaining = MAX_CHARS;
            }
            let value = limited(part, remaining);
            let target = &mut out.lines.last_mut()?.text;
            target.try_reserve(value.len()).ok()?;
            target.push_str(value);
            remaining -= value.chars().count();
        }
    }
    group(&mut out.lines)?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::Rng;

    fn rows(lyrics: &Lyrics) -> Vec<(Option<u32>, &str)> {
        lyrics.lines.iter().map(|l| (l.ms, l.text.as_str())).collect()
    }

    #[test]
    fn a_file_that_is_corrected_keeps_all_of_it() {
        let text = "[ti:A]\n[by:B]\nbefore\n[00:01.50]one\n\nbetween\n[01:02.03]<01:02.03>two <01:02.50>more\n";
        let raw = Raw::read(text);
        assert_eq!(raw.write(), text);
        assert_eq!(plain(&raw.lines[4].text), "two more");
        // one line for several times, a time that is told for all of them, and lines that are out of order
        let raw = Raw::read("[offset:+500]\n[00:03.00][00:01.00]again\nbehind\n[00:02]middle\n\n\n");
        assert_eq!(raw.write(), "[00:00.50]again\nbehind\n[00:01.50]middle\n[00:02.50]again\n");
        assert_eq!(Raw::read(""), Raw::default());
        let mut l = Line { ms: Some(62_030), text: "<01:02.03>two <01:02.50>more < 3".into() };
        moved(&mut l, Some(61_030));
        assert_eq!(l.text, "<01:01.03>two <01:01.50>more < 3");
        moved(&mut l, None);
        moved(&mut l, Some(0));
        assert_eq!(l, Line { ms: Some(0), text: "<00:00.00>two <00:00.47>more < 3".into() });
    }

    #[test]
    fn legacy_words_and_syllables() {
        let l = parse(
            b"[ti:\xce\xf1\xe5\xed\xed\xe5\xe5 \xf3\xf2\xf0\xee]\n[00:01]\xd2\xe8\xf5\xe8\xe9 \xf1\xe0\xe4",
            Kind::Lrc,
        );
        assert_eq!(l.title.as_deref(), Some("Осеннее утро"));
        assert_eq!(rows(&l), [(Some(1000), "Тихий сад")]);
        assert_eq!(rows(&parse(b"\0rus\0\xd2\xe8\xf5\xe8\xe9 \xf1\xe0\xe4", Kind::Uslt)), [(None, "Тихий сад")]);
        let mut frame = b"\0rus\x02\x01\0".to_vec();
        for (i, &b) in b"\xd2\xe8\xf5\xe8\xe9 \xf1\xe0\xe4".iter().enumerate() {
            if i == 0 {
                frame.push(b'\n');
            }
            frame.extend_from_slice(&[b, 0, 0, 0, 0, i as u8]);
        }
        let lyric = parse(&frame, Kind::Sylt);
        assert_eq!(lyric.lines.iter().map(|line| line.text.as_str()).collect::<String>(), "Тихий сад");
    }

    #[test]
    fn time_formats_and_lookup() {
        let l = parse(b"[01:02][01:02.1]a\n[01:02.12]b\n[01:02.123]c\n[12:34:56]d", Kind::Plain);
        assert_eq!(
            rows(&l),
            [(Some(62000), "a"), (Some(62100), "a"), (Some(62120), "b"), (Some(62123), "c"), (Some(754560), "d")]
        );
        for (ms, index) in [(0, 0), (62000, 0), (62099, 0), (62100, 1), (62122, 2), (62123, 3), (u32::MAX, 4)] {
            assert_eq!(l.at(ms), index);
        }
        assert_eq!(Lyrics::default().at(1), 0);
    }

    #[test]
    fn metadata_translations_and_pauses() {
        let s = "\u{feff}[TI: Blue:3 ]\r\n[ar:누리]\r[by:밤]\n[al:moon]\n\
            [0:05][00:01.23]<0:01.23>별<0:01.30>빛 <x>\n[0:03]\n\
            [0:01.230]dust\n[0:01.23]そら\n[offset:+230]";
        let l = parse(s.as_bytes(), Kind::Lrc);
        assert_eq!(l.title.as_deref(), Some("Blue:3"));
        assert_eq!(l.artist.as_deref(), Some("누리"));
        assert_eq!(l.by.as_deref(), Some("밤"));
        assert_eq!(rows(&l), [(Some(1000), "별빛 <x>\ndust\nそら"), (Some(2770), ""), (Some(4770), "별빛 <x>")]);
        assert_eq!(l.at(3000), 1);
        let tags = parse(b"preamble\n[ti:sand][ar:rain][offset:-25] [00:02]mist", Kind::Plain);
        assert_eq!(tags.title.as_deref(), Some("sand"));
        assert_eq!(tags.artist.as_deref(), Some("rain"));
        assert_eq!(rows(&tags), [(Some(2025), "mist")]);
        assert_eq!(rows(&parse(b"[00:00]x\n[offset:-72]", Kind::Plain)), [(Some(72), "x")]);
        assert_eq!(rows(&parse(b"[00:01]y\n[00:00]x\n[offset:1001]", Kind::Plain)), [(Some(0), "y\nx")]);
    }

    #[test]
    fn tag_text_is_detected_by_content() {
        for prefix in ["", "lyrics=", "SYNCEDLYRICS=", "©lyr="] {
            for kind in [Kind::Lrc, Kind::Plain] {
                let l = parse(format!("{prefix}A\r\n\r\nB=C\rD\n").as_bytes(), kind);
                assert_eq!(rows(&l), [(None, "A"), (None, ""), (None, "B=C"), (None, "D")]);
                assert_eq!(l.at(50), 0);
                let timed = parse(format!("{prefix}[00:01]orb").as_bytes(), kind);
                assert_eq!(rows(&timed), [(Some(1000), "orb")]);
            }
        }
        for empty in ["", "\n\t ", "lyrics=", "[ti:river]\n[ar:fish]"] {
            assert!(parse(empty.as_bytes(), Kind::Lrc).lines.is_empty());
        }
    }

    fn wide(s: &str, le: bool) -> Vec<u8> {
        s.encode_utf16().flat_map(|c| if le { c.to_le_bytes() } else { c.to_be_bytes() }).collect()
    }

    #[test]
    fn mp4_item() {
        let mut atom = b"\0\0\0\x20\xa9lyr\0\0\0\x18data\0\0\0\x01\0\0\0\0[0:02]AB".to_vec();
        assert_eq!(rows(&parse(&atom, Kind::Plain)), [(Some(2000), "AB")]);
        atom[19] = 2;
        atom[24..].copy_from_slice(&wide("모래바다", false));
        assert_eq!(rows(&parse(&atom, Kind::Plain)), [(None, "모래바다")]);
        for end in 0..atom.len() {
            assert!(parse(&atom[..end], Kind::Plain).lines.is_empty());
        }
    }

    #[test]
    fn utf16() {
        for le in [true, false] {
            for bom in ["", "\u{feff}"] {
                let s = wide(&format!("{bom}[01:00]꿈🪁"), le);
                assert_eq!(rows(&parse(&s, Kind::Plain)), [(Some(60000), "꿈🪁")]);
            }
        }
    }

    #[test]
    fn old_encodings() {
        for (bytes, expected) in [
            (&b"[00:01]\xb1\xb8\xb8\xa7\xb9\xd9\xb4\xd9 \xb3\xeb\xb6\xf5 \xba\xb0\xba\xfb"[..], "구름바다 노란 별빛"),
            (b"[00:01]\x82\xd0\x82\xe7\x82\xe8\x82\xbb\x82\xe7\x82\xcb\x82\xb1", "ひらりそらねこ"),
            (b"[00:01]Caf\xe9 r\xeav\xe9", "Café rêvé"),
        ] {
            assert_eq!(rows(&parse(bytes, Kind::Lrc)), [(Some(1000), expected)]);
        }
        assert_eq!(rows(&parse(b"\0eng\0Caf\xe9", Kind::Uslt)), [(None, "Café")]);
    }

    #[test]
    fn uslt() {
        assert_eq!(rows(&parse(b"\x03engnote\0one\ntwo\0", Kind::Uslt)), [(None, "one"), (None, "two")]);
        let mut be = b"\x02kor\0\0".to_vec();
        be.extend(wide("노랑", false));
        assert_eq!(rows(&parse(&be, Kind::Uslt)), [(None, "노랑")]);
        let mut data = b"\x01kor".to_vec();
        data.extend(wide("\u{feff}desc\0[00:32]별", false));
        assert_eq!(rows(&parse(&data, Kind::Uslt)), [(Some(32000), "별")]);
    }

    #[test]
    fn sylt_milliseconds_and_frames() {
        let mut data = b"\x03eng\x02\x01note\0".to_vec();
        for (s, t) in [("ice", 441u32), ("sun", 1), ("얼음", 441)] {
            data.extend(s.as_bytes());
            data.push(0);
            data.extend(t.to_be_bytes());
        }
        assert_eq!(rows(&parse(&data, Kind::Sylt)), [(Some(1), "sun"), (Some(441), "ice\n얼음")]);
        data[4] = 1;
        assert!(parse(&data, Kind::Sylt).lines.is_empty());
        assert_eq!(
            rows(&parse_with_frame(&data, Kind::Sylt, 1152, 44100)),
            [(Some(26), "sun"), (Some(11520), "ice\n얼음")]
        );
        assert_eq!(rows(&parse_with_frame(&data, Kind::Sylt, u32::MAX, 1)), [(Some(u32::MAX), "ice\nsun\n얼음")]);
    }

    #[test]
    fn sylt_syllables() {
        let mut data = b"\x01kor\x02\x01\0\0\xfe\xff".to_vec();
        for (s, t) in [("솜", 300u32), ("별", 600), ("\n바", 900), ("다", 1200)] {
            data.extend(wide(s, false));
            data.extend([0, 0]);
            data.extend(t.to_be_bytes());
        }
        assert_eq!(rows(&parse(&data, Kind::Sylt)), [(Some(300), "솜별"), (Some(900), "바다")]);
    }

    #[test]
    fn many_syllables() {
        let mut data = b"\x03eng\x02\x01\0".to_vec();
        for i in 0..5000u32 {
            if i % 10 == 0 {
                data.push(b'\n');
            }
            data.extend([b'a', 0]);
            data.extend(i.to_be_bytes());
        }
        let l = parse(&data, Kind::Sylt);
        assert_eq!(l.lines.len(), 500);
        assert_eq!(l.lines[499].ms, Some(4990));
        assert_eq!(l.lines[499].text, "aaaaaaaaaa");
        let mut capped = b"\x03eng\x02\x01\0".to_vec();
        for t in 0..MAX_LINES as u32 {
            capped.extend(b"\nx\0");
            capped.extend(t.to_be_bytes());
        }
        capped.extend([0, 0, 0, 0xff, 0xff]);
        assert_eq!(parse(&capped, Kind::Sylt).lines.len(), MAX_LINES);
    }

    #[test]
    fn shuffled_times() {
        let mut times: Vec<_> = (0..MAX_LINES as u32).map(|i| i * 1_000_001).collect();
        times[MAX_LINES - 1] = u32::MAX;
        Rng::new(27).shuffle(&mut times);
        let mut data = b"\x03eng\x02\x01\0".to_vec();
        for t in &times {
            data.extend([b'q', 0]);
            data.extend(t.to_be_bytes());
        }
        let l = parse(&data, Kind::Sylt);
        times.sort_unstable();
        assert_eq!(l.lines.len(), MAX_LINES);
        for (i, t) in times.into_iter().enumerate() {
            assert_eq!(l.lines[i].ms, Some(t));
            assert_eq!(l.at(t), i);
            assert_eq!(l.at(t.saturating_sub(1)), i.saturating_sub(1));
        }
    }

    #[test]
    fn limits() {
        let mut file = vec![b'z'; MAX_BYTES];
        assert_eq!(parse(&file, Kind::Plain).lines[0].text.len(), MAX_CHARS);
        file.push(0);
        assert!(parse(&file, Kind::Plain).lines.is_empty());
        let many = "abc\n".repeat(MAX_LINES + 100);
        assert_eq!(parse(many.as_bytes(), Kind::Plain).lines.len(), MAX_LINES);
        let long = format!("[0:00]{}\n[0:00]{}", "✨".repeat(600), "🪁".repeat(1200));
        assert_eq!(parse(long.as_bytes(), Kind::Lrc).lines[0].text.chars().count(), MAX_CHARS);
        let over = format!("{}loop", "[0:01]".repeat(MAX_LINES + 1));
        let l = parse(over.as_bytes(), Kind::Lrc);
        assert!(l.lines[0].text.starts_with("loop\nloop"));
        let repeated = format!("{}{}", "[0:01]".repeat(MAX_LINES), "🪁".repeat(MAX_CHARS));
        assert!(parse(repeated.as_bytes(), Kind::Lrc).lines.is_empty());
    }

    #[test]
    fn damaged() {
        for s in ["[00:60]", "[01:1]", "[12:a3]", "[3:🪁]", "[2:02.0000]", "[999999:59]", "[:02]"] {
            assert_eq!(rows(&parse(s.as_bytes(), Kind::Lrc)), [(None, s)]);
        }
        let data = b"\x03eng\x02\x01\0la\0\0\0\0\x01lo\0\0\0\0\x02";
        for end in 0..=data.len() {
            let l = parse(&data[..end], Kind::Sylt);
            assert_eq!(l.lines.len(), usize::from(end >= 14) + usize::from(end >= 21));
        }
        let s = format!("[00:01]{}", "<".repeat(MAX_BYTES - 7));
        assert_eq!(parse(s.as_bytes(), Kind::Lrc).lines[0].text.len(), MAX_CHARS);
    }

    #[test]
    fn mutated_tags() {
        for sample in [
            &b"[ti:A]\n[0:02][0:01.99]w<0:03.12>isp\n[offset:+9]"[..],
            b"\x01kor\x02\x01\xff\xfe\0\0\xff\xfeA\0\0\0\0\0\0\x01\n\0B\0\0\0\0\0\x02\xff",
        ] {
            let mut changed = sample.to_vec();
            for i in 0..sample.len() {
                for byte in [0, b'\n', b'<', b'[', b']', b'9', 0x80, 0xff] {
                    changed[i] = byte;
                    for hint in [Kind::Lrc, Kind::Sylt, Kind::Uslt] {
                        let l = parse(&changed, hint);
                        assert!(l.lines.windows(2).all(|pair| pair[0].ms.is_none() || pair[0].ms < pair[1].ms));
                    }
                }
                changed[i] = sample[i];
            }
        }
    }

    #[test]
    fn random_inputs() {
        let mut rng = Rng::new(952);
        let mut data = [0; 512];
        for i in 0..2048 {
            let buf = &mut data[..rng.below(513) as usize];
            for b in &mut *buf {
                *b = rng.next() as u8;
            }
            if buf.len() >= 9 && i % 2 == 0 {
                buf[..9].copy_from_slice(b"\x01kor\x02\x01\0\0X");
                buf[0] = rng.below(4) as u8;
            }
            for kind in [Kind::Plain, Kind::Lrc, Kind::Uslt, Kind::Sylt] {
                let l = parse_with_frame(buf, kind, rng.next(), rng.next());
                assert!(l.lines.len() <= MAX_LINES);
                assert!(l.lines.iter().all(|line| line.text.chars().count() <= MAX_CHARS));
                assert!(l.lines.is_sorted_by_key(|line| line.ms));
                assert!(l.at(rng.next()) < l.lines.len().max(1));
            }
        }
    }
}
